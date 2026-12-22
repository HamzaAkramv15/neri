// Настройки скриншотов: файл ~/.config/neri/shot.json принадлежит neri-shot, вкладка шелла правит его же.
// До 2.8 они лежали в настройках шелла: при первой загрузке переезжают оттуда.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct ShotCfg {
    pub dir: String,
    pub copy: bool,
    pub save: bool,
    pub loupe: bool,
    pub notify: bool,
    pub delay: u32,
    pub confirm: String,
    pub prefix: String,
    /// звук записи экрана: "off", "mic" (микрофон по умолчанию) или "system" (то, что играет)
    pub record_audio: String,
    /// папка видео записи экрана; пусто — «Видео»
    pub record_dir: String,
    /// кадров в секунду записи: 0 — как у экрана, иначе 30 или 60
    pub record_fps: u32,
    /// когда файл прочитан: neri-shot правит его и сам (кнопка таймера), шелл перечитывает перед правкой
    #[serde(skip)]
    mtime: Option<std::time::SystemTime>,
}

impl Default for ShotCfg {
    fn default() -> ShotCfg {
        ShotCfg { dir: String::new(), copy: true, save: true, loupe: true, notify: true, delay: 3, confirm: "space".into(), prefix: "neri".into(), record_audio: "off".into(), record_dir: String::new(), record_fps: 0, mtime: None }
    }
}

fn path() -> PathBuf {
    crate::config::config_dir().join("neri/shot.json")
}

fn mtime() -> Option<std::time::SystemTime> {
    std::fs::metadata(path()).and_then(|m| m.modified()).ok()
}

impl ShotCfg {
    pub fn load() -> ShotCfg {
        // файл есть — он главный: негодный ключ берётся по умолчанию, остальное остаётся, файл не переписывается
        if let Ok(t) = std::fs::read_to_string(path()) {
            let mut c: ShotCfg = neri_px::paths::lenient_json(&t);
            c.mtime = mtime();
            return c;
        }
        let old: Value = std::fs::read_to_string(crate::config::settings_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let d = ShotCfg::default();
        let b = |k: &str, v: bool| old.get(k).and_then(Value::as_bool).unwrap_or(v);
        let mut c = ShotCfg {
            dir: old.get("shotDir").and_then(Value::as_str).unwrap_or("").into(),
            copy: b("shotCopy", d.copy),
            save: b("shotSave", d.save),
            loupe: b("shotLoupe", d.loupe),
            notify: b("shotNotify", d.notify),
            delay: old.get("shotDelay").and_then(Value::as_u64).map_or(d.delay, |v| v as u32),
            confirm: if old.get("shotConfirm").and_then(Value::as_str) == Some("instant") { "instant".into() } else { d.confirm.clone() },
            prefix: d.prefix,
            record_audio: d.record_audio,
            record_dir: d.record_dir,
            record_fps: d.record_fps,
            mtime: None,
        };
        c.save();
        c
    }

    /// файл изменился с прошлого чтения (neri-shot, руками): прочитать заново; true — изменился
    pub fn fresh(&mut self) -> bool {
        if mtime() == self.mtime {
            return false;
        }
        *self = ShotCfg::load();
        true
    }

    pub fn save(&mut self) {
        let _ = crate::config::write_state(&path(), &(serde_json::to_string_pretty(self).unwrap_or_default() + "\n"), "the screenshot settings");
        self.mtime = mtime();
    }

    /// куда лягут снимки: для подсказки в поле
    /// куда ложатся видео записи экрана
    pub fn record_folder(&self) -> PathBuf {
        let d = self.record_dir.trim();
        if d.is_empty() {
            crate::config::home().join("Videos")
        } else {
            neri_px::paths::expand(d)
        }
    }

    pub fn folder(&self) -> PathBuf {
        let d = self.dir.trim();
        if d.is_empty() {
            neri_px::paths::pictures().join("Screenshots")
        } else {
            neri_px::paths::expand(d)
        }
    }
}
