// Страховка конфига niri. Всё, что neri пишет в ~/.config/neri/niri, niri читает целиком вместе с конфигом человека: одна плохая часть,
// и niri стартует без неё (и без шелла). Поэтому запись части проверяется `niri validate`, и если после неё конфиг перестал быть
// годным (а до неё был), файл возвращается как был, причина записывается, а шелл не теряет рабочий стол. После каждой удачной записи
// лежит «последняя рабочая копия» всего конфига (config.kdl и части); `neri niri guard` при входе (и руками) возвращает её, если
// конфиг сломан, а сломанный оставляет рядом с пометкой времени.

use std::io;
use std::path::{Path, PathBuf};

/// где лежит последняя рабочая копия
pub fn store_dir() -> PathBuf {
    neri_px::paths::state_dir().join("niri-last-good")
}

/// где записано, что niri отверг последнюю запись neri (читает `neri doctor` и настройки)
pub fn rejected_path() -> PathBuf {
    neri_px::paths::state_dir().join("niri-rejected.txt")
}

/// часть neri в ~/.config/neri/niri: её запись проверяется
pub fn watches(path: &Path) -> bool {
    path.parent() == Some(crate::dirs::niri_dir().as_path()) && path.extension().is_some_and(|e| e == "kdl")
}

/// файлы, из которых состоит рабочий конфиг: (где лежит, имя в копии). config.kdl — ссылка (Nix, стой-репо): её не трогаем
fn tracked(cfg: &Path, parts_dir: &Path) -> Vec<(PathBuf, String)> {
    let mut v = Vec::new();
    if std::fs::symlink_metadata(cfg).map(|m| m.file_type().is_file()).unwrap_or(false) {
        v.push((cfg.to_path_buf(), "config.kdl".to_string()));
    }
    if let Ok(rd) = std::fs::read_dir(parts_dir) {
        let mut names: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "kdl") && p.is_file()).collect();
        names.sort();
        for p in names {
            if let Some(n) = p.file_name() {
                v.push((p.clone(), format!("niri/{}", n.to_string_lossy())));
            }
        }
    }
    v
}

/// запомнить текущее состояние как рабочее (после удачной проверки)
fn save_last_good(cfg: &Path, parts_dir: &Path, store: &Path) {
    let files = tracked(cfg, parts_dir);
    crate::config::mkdirs(store.join("niri"));
    for (live, name) in &files {
        if let Ok(text) = std::fs::read_to_string(live) {
            note(neri_px::paths::write_atomic_private(&store.join(name), &text), "the last good copy");
        }
    }
    // части, которых больше нет, не должны вернуться при откате
    if let Ok(rd) = std::fs::read_dir(store.join("niri")) {
        for e in rd.flatten() {
            let name = format!("niri/{}", e.file_name().to_string_lossy());
            if !files.iter().any(|(_, n)| *n == name) {
                crate::config::rm_file(e.path());
            }
        }
    }
}

/// a failure of the safety net itself is said on stderr (it must never fail silently)
fn note<T>(r: io::Result<T>, what: &str) {
    if let Err(e) = r {
        eprintln!("neri: {what}: {e}");
    }
}

fn record_rejection(path: &Path, why: &str, rejected: &Path) {
    let line = format!(
        "{}\n{}\n{}\n",
        crate::tf!("niri отверг запись neri, файл возвращён как был", "niri rejected a write by neri; the file was put back as it was", "o niri recusou uma gravação do neri; o arquivo voltou ao que era"),
        path.display(),
        why
    );
    eprintln!("neri: {}", line.replace('\n', " "));
    note(neri_px::paths::write_atomic_private(rejected, &line), "the record of the rejected write");
}

/// запись части с проверкой. `validate` — проверка всего конфига; `store` и `rejected` — где копия и пометка (в тестах — своя папка)
pub fn write_with(path: &Path, text: &str, cfg: &Path, validate: &dyn Fn() -> Result<(), String>, store: &Path, rejected: &Path) -> io::Result<()> {
    // one writer at a time (the shell and a `neri` command): two could otherwise interleave the write with the other's put-back
    let _lock = crate::flock::exclusive(store);
    let before = std::fs::read(path).ok();
    if before.as_deref() == Some(text.as_bytes()) {
        return Ok(());
    }
    // конфиг уже был сломан не нами (опечатка человека): наша запись не виновата и не откатывается, но и «рабочей» копией не становится
    let was_ok = validate().is_ok();
    neri_px::paths::write_atomic(path, text)?;
    if !was_ok {
        return Ok(());
    }
    let parts_dir = path.parent().unwrap_or(Path::new("."));
    match validate() {
        Ok(()) => {
            save_last_good(cfg, parts_dir, store);
            crate::config::rm_file(rejected);
            Ok(())
        }
        Err(why) => {
            match before {
                Some(old) => {
                    note(neri_px::paths::write_atomic(path, &String::from_utf8_lossy(&old)), "putting the rejected file back");
                }
                None => {
                    crate::config::rm_file(path);
                }
            }
            record_rejection(path, &why, rejected);
            Err(io::Error::other(why))
        }
    }
}

/// то же с настоящими niri и папками
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    let cfg = crate::niricfg::config_path();
    let r = write_with(path, text, &cfg, &|| crate::niricfg::validate(&cfg), &store_dir(), &rejected_path());
    if let Err(e) = &r {
        // the history says it too (ADR 0012): a write that niri refused and that was put back
        crate::txlog::note("niri config guard", &format!("put back {} (niri refused it)", path.display()), crate::txlog::Class::Reversible, serde_json::json!({"kind": "niri-config", "file": path.display().to_string(), "why": e.to_string().lines().find(|l| l.chars().any(|c| c.is_alphanumeric())).unwrap_or("")}));
    }
    r
}

/// вернуть последнюю рабочую копию, если конфиг сломан. Ответ — что сделано (или почему нет); Err — нечего возвращать или не вышло
pub fn guard_with(cfg: &Path, parts_dir: &Path, validate: &dyn Fn() -> Result<(), String>, store: &Path, now: u64) -> Result<String, String> {
    let _lock = crate::flock::exclusive(store);
    let Err(why) = validate() else {
        save_last_good(cfg, parts_dir, store);
        return Ok(crate::tf!("конфиг niri в порядке", "the niri config is fine", "a configuração do niri está em ordem"));
    };
    if !store.join("niri").is_dir() && !store.join("config.kdl").is_file() {
        return Err(crate::tf!("конфиг niri сломан, а рабочей копии ещё нет: {}", "the niri config is broken and there is no good copy yet: {}", "a configuração do niri está quebrada e ainda não há cópia boa: {}", why));
    }
    // сломанное — рядом, не в мусор: человек потом найдёт свою опечатку
    let broken = store.parent().unwrap_or(Path::new(".")).join(format!("niri-broken-{now}"));
    crate::config::mkdirs(broken.join("niri"));
    for (live, name) in tracked(cfg, parts_dir) {
        if let Ok(t) = std::fs::read_to_string(&live) {
            note(neri_px::paths::write_atomic_private(&broken.join(&name), &t), "keeping the broken file");
        }
    }
    // every file of the good copy goes back to where it lives (a part the person deleted too)
    let mut targets = tracked(cfg, parts_dir);
    for e in std::fs::read_dir(store.join("niri")).into_iter().flatten().flatten() {
        let name = format!("niri/{}", e.file_name().to_string_lossy());
        if !targets.iter().any(|(_, n)| *n == name) {
            targets.push((parts_dir.join(e.file_name()), name));
        }
    }
    let mut put_back = 0;
    for (live, name) in targets {
        if let Ok(good) = std::fs::read_to_string(store.join(&name)) {
            if neri_px::paths::write_atomic(&live, &good).is_ok() {
                put_back += 1;
            }
        }
    }
    match validate() {
        Ok(()) => Ok(crate::tf!("конфиг niri был сломан ({}); возвращена последняя рабочая копия ({} файлов), сломанный — в {}", "the niri config was broken ({}); the last good copy is back ({} files), the broken one is in {}", "a configuração do niri estava quebrada ({}); a última cópia boa voltou ({} arquivos), a quebrada está em {}", why.lines().map(str::trim).find(|l| l.chars().any(|c| c.is_alphanumeric())).unwrap_or(""), put_back, neri_px::paths::pretty(&broken))),
        Err(still) => Err(crate::tf!("конфиг niri сломан, и последняя рабочая копия тоже не помогла: {}", "the niri config is broken and the last good copy did not help either: {}", "a configuração do niri está quebrada e a última cópia boa também não ajudou: {}", still)),
    }
}

pub fn guard() -> Result<String, String> {
    let cfg = crate::niricfg::config_path();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let was_broken = crate::niricfg::validate(&cfg).is_err();
    let r = guard_with(&cfg, &crate::dirs::niri_dir(), &|| crate::niricfg::validate(&cfg), &store_dir(), now);
    if was_broken {
        if let Ok(said) = &r {
            crate::txlog::note("niri config guard", "the niri config was broken: the last good copy is back", crate::txlog::Class::Partly, serde_json::json!({"kind": "niri-config", "said": said}));
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a stand-in for `niri validate`: the config is bad when any file of it holds the word BAD
    fn checker(files: Vec<PathBuf>) -> impl Fn() -> Result<(), String> {
        move || {
            for f in &files {
                if std::fs::read_to_string(f).unwrap_or_default().contains("BAD") {
                    return Err(format!("error in {}", f.display()));
                }
            }
            Ok(())
        }
    }

    struct Fx {
        cfg: PathBuf,
        parts: PathBuf,
        store: PathBuf,
        rej: PathBuf,
    }
    fn fx(name: &str) -> Fx {
        let d = neri_px::paths::private_tmp(name).unwrap();
        let parts = d.join("niri");
        std::fs::create_dir_all(&parts).unwrap();
        let cfg = d.join("config.kdl");
        std::fs::write(&cfg, "include \"niri/neri.kdl\"\n").unwrap();
        Fx { cfg, parts, store: d.join("store"), rej: d.join("rejected.txt") }
    }

    #[test]
    fn a_part_that_breaks_the_config_is_put_back_and_the_reason_is_kept() {
        let f = fx("cfgguard-a");
        let v = checker(vec![f.cfg.clone(), f.parts.join("binds.kdl"), f.parts.join("rules.kdl")]);
        let binds = f.parts.join("binds.kdl");
        write_with(&binds, "binds {}\n", &f.cfg, &v, &f.store, &f.rej).unwrap();
        assert_eq!(std::fs::read_to_string(&binds).unwrap(), "binds {}\n");
        assert!(f.store.join("niri/binds.kdl").is_file(), "a good write makes the last good copy");
        // a bad write: refused, the file is as before, the reason is on record
        let e = write_with(&binds, "binds { BAD\n", &f.cfg, &v, &f.store, &f.rej).unwrap_err();
        assert!(e.to_string().contains("binds.kdl"), "{e}");
        assert_eq!(std::fs::read_to_string(&binds).unwrap(), "binds {}\n");
        assert!(std::fs::read_to_string(&f.rej).unwrap().contains("binds.kdl"));
        // a new file that is bad is removed again
        let rules = f.parts.join("rules.kdl");
        assert!(write_with(&rules, "BAD", &f.cfg, &v, &f.store, &f.rej).is_err());
        assert!(!rules.exists());
        // the next good write clears the record
        write_with(&binds, "binds { x }\n", &f.cfg, &v, &f.store, &f.rej).unwrap();
        assert!(!f.rej.exists());
    }

    #[test]
    fn two_writers_cannot_interleave_a_write_and_the_put_back() {
        let f = std::sync::Arc::new(fx("cfgguard-race"));
        let binds = f.parts.join("binds.kdl");
        std::fs::write(&binds, "binds {}\n").unwrap();
        let inner = checker(vec![f.cfg.clone(), binds.clone()]);
        let slow = move || {
            std::thread::sleep(std::time::Duration::from_millis(3));
            inner()
        };
        let slow = std::sync::Arc::new(slow);
        let mut hs = vec![];
        for t in 0..2 {
            let (f, binds, v) = (f.clone(), binds.clone(), slow.clone());
            hs.push(std::thread::spawn(move || {
                for i in 0..12 {
                    let text = if t == 0 { format!("binds {{ good {i} }}\n") } else { "binds { BAD }\n".to_string() };
                    drop(write_with(&binds, &text, &f.cfg, &*v, &f.store, &f.rej));
                }
            }));
        }
        for h in hs {
            h.join().unwrap();
        }
        let end = std::fs::read_to_string(&binds).unwrap();
        assert!(!end.contains("BAD"), "a rejected write is never left behind by an interleaved put-back: {end}");
    }

    #[test]
    fn a_config_that_was_already_broken_by_hand_is_not_blamed_on_neri() {
        let f = fx("cfgguard-b");
        std::fs::write(&f.cfg, "BAD typo by the person\n").unwrap();
        let v = checker(vec![f.cfg.clone()]);
        let p = f.parts.join("base.kdl");
        write_with(&p, "x {}\n", &f.cfg, &v, &f.store, &f.rej).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "x {}\n", "the write stands: it was not what broke the config");
        assert!(!f.store.join("niri/base.kdl").exists(), "a broken config never becomes the last good copy");
    }

    #[test]
    fn guard_brings_the_last_good_copy_back_and_keeps_the_broken_one() {
        let f = fx("cfgguard-c");
        let v = checker(vec![f.cfg.clone(), f.parts.join("binds.kdl")]);
        let binds = f.parts.join("binds.kdl");
        std::fs::write(&binds, "binds { ok }\n").unwrap();
        assert!(guard_with(&f.cfg, &f.parts, &v, &f.store, 1).is_ok(), "a good config makes the copy");
        // the person breaks both files by hand
        std::fs::write(&f.cfg, "BAD\n").unwrap();
        std::fs::write(&binds, "binds { BAD }\n").unwrap();
        let said = guard_with(&f.cfg, &f.parts, &v, &f.store, 42).unwrap();
        assert!(!said.is_empty());
        assert_eq!(std::fs::read_to_string(&f.cfg).unwrap(), "include \"niri/neri.kdl\"\n");
        assert_eq!(std::fs::read_to_string(&binds).unwrap(), "binds { ok }\n");
        let broken = f.store.parent().unwrap().join("niri-broken-42");
        assert!(std::fs::read_to_string(broken.join("config.kdl")).unwrap().contains("BAD"), "the broken file is kept");
        assert!(std::fs::read_to_string(broken.join("niri/binds.kdl")).unwrap().contains("BAD"));
    }

    #[test]
    fn guard_with_nothing_to_return_says_so() {
        let f = fx("cfgguard-d");
        std::fs::write(&f.cfg, "BAD\n").unwrap();
        let v = checker(vec![f.cfg.clone()]);
        let e = guard_with(&f.cfg, &f.parts, &v, &f.store, 1).unwrap_err();
        assert!(e.contains("no good copy yet") || e.contains("рабочей копии"), "{e}"); // i18n-ok
    }
}
