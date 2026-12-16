// The safety net of customization (CU7): snapshots of the settings, "last good", a broken file that is kept, and a way back.
// Whatever a person does in settings, the file before it is somewhere they can return to; a configuration the shell cannot read never
// costs them the file: it is copied aside, the shell starts with the defaults and says so.
// i18n: tf!

use std::path::{Path, PathBuf};

/// at most this many snapshots are kept (the oldest go first); "last good" and broken files are not counted
const KEEP: usize = 30;
/// a snapshot is made before a write when the newest one is older than this: sliders write often, a snapshot per drag would be noise
const EVERY: u64 = 600;

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn dir() -> PathBuf {
    crate::config::state_dir().join("config-snapshots")
}

/// the snapshots in `d`, newest first: (time, reason, path)
pub fn list_in(d: &Path) -> Vec<(u64, String, PathBuf)> {
    let mut v: Vec<(u64, String, PathBuf)> = std::fs::read_dir(d)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().to_string();
                    let stem = name.strip_suffix(".json")?;
                    let (t, reason) = stem.split_once('-')?;
                    Some((t.parse::<u64>().ok()?, reason.to_string(), e.path()))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    v
}

/// can this text be the settings file (a JSON object)? An empty or half-written file cannot
pub fn readable(text: &str) -> bool {
    valid(text)
}

fn valid(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text).map(|v| v.is_object()).unwrap_or(false)
}

/// copy `file` into `d` as a snapshot with a reason (a short word), unless it is not a valid configuration or equals the newest snapshot
pub fn take_in(d: &Path, file: &Path, reason: &str, at: u64) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    if !valid(&text) {
        return None;
    }
    let all = list_in(d);
    if let Some((_, _, newest)) = all.first() {
        if std::fs::read_to_string(newest).ok().as_deref() == Some(text.as_str()) {
            return None;
        }
    }
    std::fs::create_dir_all(d).ok()?;
    let reason: String = reason.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
    let p = d.join(format!("{at}-{reason}.json"));
    std::fs::write(&p, text).ok()?;
    // keep the newest KEEP
    for (_, _, old) in list_in(d).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old);
    }
    Some(p)
}

/// called before the settings file is written: a snapshot of what is there now, at most one per ten minutes
pub fn before_write() {
    let d = dir();
    let recent = list_in(&d).first().map(|(t, _, _)| now().saturating_sub(*t) < EVERY).unwrap_or(false);
    if !recent {
        take_in(&d, &crate::config::settings_path(), "auto", now());
    }
}

/// a snapshot on request (before a big change: a preset, an import, a reset), whatever the clock says
pub fn take(reason: &str) -> Option<PathBuf> {
    take_in(&dir(), &crate::config::settings_path(), reason, now())
}

pub fn last_good_path() -> PathBuf {
    dir().join("last-good.json")
}

/// the shell has been up long enough that this configuration works: remember it
pub fn mark_good() {
    if let Ok(t) = std::fs::read_to_string(crate::config::settings_path()) {
        if valid(&t) {
            // atomically, and a failure is said (stderr; there is no card for a background copy): a torn last-good is worse than none
            let _ = crate::config::write_state(&last_good_path(), &t, "the last good settings copy");
        }
    }
}

/// the file is there but is not a JSON object: keep it aside under a name that says so (never overwritten), return where it went
pub fn keep_broken_in(file: &Path, d: &Path, at: u64) -> Option<PathBuf> {
    let text = std::fs::read_to_string(file).ok()?;
    if valid(&text) || text.trim().is_empty() {
        return None;
    }
    std::fs::create_dir_all(d).ok()?;
    let p = d.join(format!("broken-{at}.json"));
    if p.exists() {
        return Some(p);
    }
    std::fs::write(&p, text).ok()?;
    Some(p)
}

pub fn keep_broken() -> Option<PathBuf> {
    keep_broken_in(&crate::config::settings_path(), &dir(), now())
}

/// the newest broken file, if there is one newer than the newest good write (for the health page)
pub fn broken_files() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir()).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("broken-"))).collect()).unwrap_or_default();
    v.sort();
    v.reverse();
    v
}

/// put snapshot `which` ("last-good", or its index in `list_in`: 1 = newest) back, after a snapshot of what is there now
pub fn restore_in(d: &Path, target: &Path, which: &str) -> Result<String, String> {
    let from = if which == "last-good" {
        d.join("last-good.json")
    } else {
        let n: usize = which.parse().map_err(|_| crate::tf!("номер снимка или last-good", "a snapshot number or last-good", "um número de snapshot ou last-good"))?;
        list_in(d).get(n.wrapping_sub(1)).map(|x| x.2.clone()).ok_or_else(|| crate::tf!("нет такого снимка", "there is no such snapshot", "não existe esse snapshot"))?
    };
    let text = std::fs::read_to_string(&from).map_err(|_| crate::tf!("нет такого снимка", "there is no such snapshot", "não existe esse snapshot"))?;
    if !valid(&text) {
        return Err(crate::tf!("снимок повреждён", "the snapshot is damaged", "o snapshot está danificado"));
    }
    take_in(d, target, "before_restore", now());
    neri_px::paths::write_atomic(target, &text).map_err(|e| e.to_string())?;
    Ok(from.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
}

/// what the start of the shell found about the settings file and did (K-04)
#[derive(Debug, PartialEq)]
pub enum Healed {
    Nothing,
    /// the file could not be read (not JSON, or empty): it was kept aside (None: empty, nothing to keep) and the last good copy put back
    Broken { kept: Option<PathBuf>, restored: String },
    /// the file could not be read and there is no good copy yet: the shell starts with the defaults, the file is kept aside
    BrokenNoGood { kept: Option<PathBuf> },
    /// the shell crashed `LIMIT` times in a row: the last good copy replaces the settings (what was there is a snapshot, `before_autorestore`)
    CrashLoop { restored: String },
}

/// Before the settings are read: a file that cannot be read, or a crash loop, puts the last good copy back by itself.
/// `crashes`: panics and bad exits in the last ten minutes. Never overwrites the person's file without keeping it (a broken one is kept
/// aside, a readable one is snapshotted first); an unreadable last-good is not used.
pub fn heal_in(d: &Path, target: &Path, crashes: u32, at: u64) -> Healed {
    let Ok(text) = std::fs::read_to_string(target) else { return Healed::Nothing };
    let good = std::fs::read_to_string(d.join("last-good.json")).ok().filter(|t| valid(t));
    if !valid(&text) {
        let kept = keep_broken_in(target, d, at);
        return match good {
            Some(_) => match restore_in(d, target, "last-good") {
                Ok(name) => Healed::Broken { kept, restored: name },
                Err(e) => {
                    eprintln!("neri: the last good settings could not be put back: {e}");
                    Healed::BrokenNoGood { kept }
                }
            },
            None => Healed::BrokenNoGood { kept },
        };
    }
    if crashes >= crate::crashlog::LIMIT {
        if let Some(g) = good {
            if g != text {
                take_in(d, target, "before_autorestore", at);
                return match restore_in(d, target, "last-good") {
                    Ok(name) => Healed::CrashLoop { restored: name },
                    Err(e) => {
                        eprintln!("neri: the last good settings could not be put back: {e}");
                        Healed::Nothing
                    }
                };
            }
        }
    }
    Healed::Nothing
}

static HEALED: std::sync::OnceLock<Healed> = std::sync::OnceLock::new();

/// the shell's start, before `Settings::load`: heal, and remember what was done for the notice (`healed()`)
pub fn heal_at_start() {
    let h = heal_in(&dir(), &crate::config::settings_path(), crate::crashlog::crashes_within(crate::crashlog::WINDOW), now());
    if h != Healed::Nothing {
        eprintln!("neri: settings healed at start: {h:?}");
    }
    let _ = HEALED.set(h);
}

pub fn healed() -> &'static Healed {
    HEALED.get().unwrap_or(&Healed::Nothing)
}

pub fn cli(args: &[&str]) -> i32 {
    match args {
        ["snapshots"] | [] => {
            let all = list_in(&dir());
            if all.is_empty() {
                println!("{}", crate::tf!("Снимков пока нет: они появляются перед изменениями настроек.", "No snapshots yet: they appear before settings change.", "Ainda não há snapshots: eles aparecem antes de mudanças nas configurações."));
            }
            for (i, (t, reason, _)) in all.iter().enumerate() {
                let tm = neri_px::time::local_tm(*t as i64);
                println!("{:>3}  {:04}-{:02}-{:02} {:02}:{:02}  {reason}", i + 1, tm.year, tm.mon, tm.day, tm.hour, tm.min);
            }
            if last_good_path().exists() {
                println!("{}", crate::tf!("last-good  последняя конфигурация, с которой шелл проработал", "last-good  the last configuration the shell ran well with", "last-good  a última configuração com a qual o shell funcionou bem"));
            }
            0
        }
        ["snapshot"] => match take("manual") {
            Some(p) => {
                println!("{}", p.display());
                0
            }
            None => {
                println!("{}", crate::tf!("Настройки не изменились с последнего снимка.", "The settings have not changed since the last snapshot.", "As configurações não mudaram desde o último snapshot."));
                0
            }
        },
        ["restore", which] => match restore_in(&dir(), &crate::config::settings_path(), which) {
            Ok(name) => {
                let _ = crate::ipc::send("reload");
                println!("{}", crate::tf!("Вернул {}. Прежние настройки сохранены снимком before_restore.", "Restored {}. The settings from before are kept as the snapshot before_restore.", "Restaurado {}. As configurações anteriores foram guardadas no snapshot before_restore.", name));
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        _ => {
            eprintln!("neri config snapshots | snapshot | restore <N|last-good>");
            2
        }
    }
}

impl crate::app::App {
    /// at the start: say what `heal_at_start` did (a few seconds later, when there is a screen to put a card on)
    pub fn heal_notice(&mut self) {
        let shown = |k: &Option<PathBuf>| k.as_ref().map(|p| p.display().to_string());
        match healed() {
            Healed::Nothing => {}
            Healed::Broken { kept, restored: _ } => {
                let body = match shown(kept) {
                    Some(p) => crate::tf!("файл настроек был повреждён; он сохранён здесь: {}", "the settings file was damaged; it is kept here: {}", "o arquivo de configurações estava danificado; ele foi guardado aqui: {}", p),
                    None => crate::tf!("файл настроек был пуст", "the settings file was empty", "o arquivo de configurações estava vazio"),
                };
                self.notice_later("настройки не читались: вернули последнюю рабочую копию", &body);
            }
            Healed::BrokenNoGood { kept } => {
                let body = match shown(kept) {
                    Some(p) => crate::tf!("повреждённый файл сохранён здесь: {}. Рабочей копии ещё нет, поэтому всё по умолчанию", "the damaged file is kept here: {}. There is no good copy yet, so everything is at its defaults", "o arquivo danificado foi guardado aqui: {}. Ainda não há uma cópia boa, então tudo está no padrão", p),
                    None => crate::tf!("файл настроек пуст. Всё по умолчанию", "the settings file is empty. Everything is at its defaults", "o arquivo de configurações está vazio. Tudo está no padrão"),
                };
                self.notice_later("настройки не читаются: начали с обычных", &body);
            }
            Healed::CrashLoop { .. } => {
                let body = crate::tf!("шелл падал три раза подряд. Прежние настройки сохранены снимком: «neri config restore 1» вернёт их", "the shell crashed three times in a row. The settings from before are kept as a snapshot: “neri config restore 1” brings them back", "o shell travou três vezes seguidas. As configurações anteriores foram guardadas em um snapshot: “neri config restore 1” as traz de volta");
                self.notice_later("после сбоев вернули последние рабочие настройки", &body);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("neri-cfgsnap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_snapshot_is_taken_once_per_content_and_pruned() {
        let root = tmp("take");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::write(&cfg, r##"{"accent":"#112233"}"##).unwrap();
        assert!(take_in(&snaps, &cfg, "auto", 1000).is_some());
        assert!(take_in(&snaps, &cfg, "auto", 1001).is_none(), "the same content is not snapshotted twice");
        std::fs::write(&cfg, r##"{"accent":"#445566"}"##).unwrap();
        assert!(take_in(&snaps, &cfg, "preset", 1002).is_some());
        assert_eq!(list_in(&snaps).len(), 2);
        assert_eq!(list_in(&snaps)[0].1, "preset", "newest first");
        for i in 0..40 {
            std::fs::write(&cfg, format!(r#"{{"n":{i}}}"#)).unwrap();
            take_in(&snaps, &cfg, "auto", 2000 + i);
        }
        assert_eq!(list_in(&snaps).len(), KEEP);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_broken_file_is_never_snapshotted_and_is_kept_aside() {
        let root = tmp("broken");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::write(&cfg, "{ this is not json").unwrap();
        assert!(take_in(&snaps, &cfg, "auto", 1000).is_none(), "a broken file would poison the snapshots");
        let kept = keep_broken_in(&cfg, &snaps, 1234).expect("kept aside");
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "{ this is not json");
        std::fs::write(&cfg, r#"{"a":1}"#).unwrap();
        assert!(keep_broken_in(&cfg, &snaps, 1235).is_none(), "a good file is not 'broken'");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn restoring_round_trips_and_keeps_what_was_there() {
        let root = tmp("restore");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::write(&cfg, r#"{"v":"old"}"#).unwrap();
        take_in(&snaps, &cfg, "auto", 1000).unwrap();
        std::fs::write(&cfg, r#"{"v":"new"}"#).unwrap();
        let got = restore_in(&snaps, &cfg, "1").unwrap();
        assert!(got.starts_with("1000-"));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"old"}"#);
        // what was there before the restore is itself a snapshot: restoring is undoable
        assert!(list_in(&snaps).iter().any(|(_, r, p)| r == "before_restore" && std::fs::read_to_string(p).unwrap() == r#"{"v":"new"}"#));
        assert!(restore_in(&snaps, &cfg, "99").is_err());
        assert!(restore_in(&snaps, &cfg, "nonsense").is_err());
        std::fs::write(snaps.join("last-good.json"), r#"{"v":"good"}"#).unwrap();
        restore_in(&snaps, &cfg, "last-good").unwrap();
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"good"}"#);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn an_unreadable_file_is_kept_aside_and_the_last_good_comes_back() {
        let root = tmp("heal-broken");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::create_dir_all(&snaps).unwrap();
        std::fs::write(snaps.join("last-good.json"), r#"{"v":"good"}"#).unwrap();
        std::fs::write(&cfg, "{ half written").unwrap();
        let h = heal_in(&snaps, &cfg, 0, 5000);
        let Healed::Broken { kept, restored } = h else { panic!("{h:?}") };
        assert_eq!(restored, "last-good.json");
        assert_eq!(std::fs::read_to_string(kept.unwrap()).unwrap(), "{ half written", "the broken file is kept");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"good"}"#);
        // an empty file reads as half written too
        std::fs::write(&cfg, "  \n").unwrap();
        assert!(matches!(heal_in(&snaps, &cfg, 0, 5001), Healed::Broken { kept: None, .. }));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"good"}"#);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn with_no_good_copy_the_broken_file_is_only_kept() {
        let root = tmp("heal-nogood");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::write(&cfg, "not json").unwrap();
        assert!(matches!(heal_in(&snaps, &cfg, 0, 1), Healed::BrokenNoGood { kept: Some(_) }));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "not json", "nothing is overwritten without a good copy");
        // a damaged last-good is not used
        std::fs::create_dir_all(&snaps).unwrap();
        std::fs::write(snaps.join("last-good.json"), "{ also broken").unwrap();
        assert!(matches!(heal_in(&snaps, &cfg, 0, 2), Healed::BrokenNoGood { .. }));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "not json");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_crash_loop_puts_the_last_good_back_and_keeps_what_was_there() {
        let root = tmp("heal-loop");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::create_dir_all(&snaps).unwrap();
        std::fs::write(snaps.join("last-good.json"), r#"{"v":"good"}"#).unwrap();
        std::fs::write(&cfg, r#"{"v":"new and crashing"}"#).unwrap();
        // two crashes are not a loop
        assert_eq!(heal_in(&snaps, &cfg, crate::crashlog::LIMIT - 1, 1), Healed::Nothing);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"new and crashing"}"#);
        assert!(matches!(heal_in(&snaps, &cfg, crate::crashlog::LIMIT, 2), Healed::CrashLoop { .. }));
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"good"}"#);
        assert!(list_in(&snaps).iter().any(|(_, r, p)| r == "before_autorestore" && std::fs::read_to_string(p).unwrap() == r#"{"v":"new and crashing"}"#), "what was replaced can be had back");
        // the loop's log is still there on the next start: the same good file is not touched again
        assert_eq!(heal_in(&snaps, &cfg, crate::crashlog::LIMIT, 3), Healed::Nothing);
        // and a loop with nothing different to restore changes nothing
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_good_file_and_no_crashes_are_left_alone() {
        let root = tmp("heal-ok");
        let (snaps, cfg) = (root.join("snaps"), root.join("shell.json"));
        std::fs::create_dir_all(&snaps).unwrap();
        std::fs::write(snaps.join("last-good.json"), r#"{"v":"old good"}"#).unwrap();
        std::fs::write(&cfg, r#"{"v":"mine"}"#).unwrap();
        assert_eq!(heal_in(&snaps, &cfg, 0, 1), Healed::Nothing);
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), r#"{"v":"mine"}"#);
        // no file at all: the defaults, nothing to heal
        std::fs::remove_file(&cfg).unwrap();
        assert_eq!(heal_in(&snaps, &cfg, 5, 2), Healed::Nothing);
        let _ = std::fs::remove_dir_all(root);
    }
}
