// Что выбирали в поиске: сколько раз и когда в последний раз. Из этого — надбавка к рангу (не больше MAX_BOOST)
// и подсказки до набора («недавнее»). Хранится только у владельца (0600, папка состояния), в простом тексте
// «ключ \t число \t секунда»; файлы и буфер сюда не пишутся, если провайдер так сказал (Hit::private).

use super::rank::MAX_BOOST;
use std::collections::HashMap;
#[cfg(test)]
use std::path::Path;

/// столько ключей помним; лишние — самые давние уходят первыми
#[cfg(test)]
const KEEP: usize = 400;
/// длина ключа: больше — не запоминаем (длинный путь, мусор)
const MAX_KEY: usize = 300;

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Usage {
    map: HashMap<String, (u32, u64)>,
}

/// частота с поправкой на давность (как в лаунчере): недавнее весит больше давнего при равном числе выборов
pub fn frecency(count: u32, last: u64, now: u64) -> f32 {
    let days = now.saturating_sub(last) / 86400;
    let k = match days {
        0..=3 => 1.0,
        4..=14 => 0.7,
        15..=60 => 0.45,
        _ => 0.25,
    };
    count.min(40) as f32 * k
}

impl Usage {
    /// из чужой памяти выбора (launch.json лаунчера): (ключ, число выборов, секунда последнего)
    pub fn from_counts(items: impl Iterator<Item = (String, u32, u64)>) -> Usage {
        let mut u = Usage::default();
        for (k, n, last) in items {
            if !k.is_empty() && k.len() <= MAX_KEY && !k.contains(['\t', '\n', '\r']) {
                u.map.insert(k, (n, last));
            }
        }
        u
    }

    /// надбавка к рангу: 0 если не выбирали; растёт как корень, потолок MAX_BOOST
    pub fn boost(&self, key: &str, now: u64) -> i32 {
        let Some(&(n, last)) = self.map.get(key) else { return 0 };
        ((frecency(n, last, now) / 40.0).sqrt() * MAX_BOOST as f32).round() as i32
    }

    /// самые «живые» ключи с этим началом: по частоте и давности, не больше n
    pub fn top(&self, prefix: &str, n: usize, now: u64) -> Vec<String> {
        let mut v: Vec<(&String, f32, u64)> =
            self.map.iter().filter(|(k, _)| k.starts_with(prefix)).map(|(k, &(c, l))| (k, frecency(c, l, now), l)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(b.0)));
        v.into_iter().take(n).map(|x| x.0.clone()).collect()
    }
}

/// запись, обход и файл: пока лаунчер хранит выбор сам (launch.json), здесь только проверяется
#[cfg(test)]
impl Usage {
    /// запомнить выбор
    pub fn record(&mut self, key: &str, now: u64) {
        if key.is_empty() || key.len() > MAX_KEY || key.contains(['\t', '\n', '\r']) {
            return;
        }
        let e = self.map.entry(key.to_string()).or_insert((0, now));
        e.0 = e.0.saturating_add(1);
        e.1 = now;
        if self.map.len() > KEEP + KEEP / 4 {
            self.trim();
        }
    }

    fn trim(&mut self) {
        let mut v: Vec<(&String, u64)> = self.map.iter().map(|(k, e)| (k, e.1)).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        let drop: Vec<String> = v.into_iter().skip(KEEP).map(|x| x.0.clone()).collect();
        for k in drop {
            self.map.remove(&k);
        }
    }

    /// забыть всё про ключи с этим началом («file:» — стереть память о файлах)
    pub fn forget_prefix(&mut self, prefix: &str) {
        self.map.retain(|k, _| !k.starts_with(prefix));
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn to_text(&self) -> String {
        let mut v: Vec<_> = self.map.iter().collect();
        v.sort_by(|a, b| a.0.cmp(b.0));
        v.iter().map(|(k, (c, l))| format!("{k}\t{c}\t{l}\n")).collect()
    }

    /// разбор; битые строки пропускаются, а не роняют загрузку
    pub fn from_text(t: &str) -> Usage {
        let mut u = Usage::default();
        for line in t.lines().take(KEEP * 2) {
            let mut p = line.split('\t');
            let (Some(k), Some(c), Some(l), None) = (p.next(), p.next(), p.next(), p.next()) else { continue };
            let (Ok(c), Ok(l)) = (c.parse::<u32>(), l.parse::<u64>()) else { continue };
            if !k.is_empty() && k.len() <= MAX_KEY {
                u.map.insert(k.to_string(), (c, l));
            }
        }
        if u.map.len() > KEEP {
            u.trim();
        }
        u
    }

    pub fn load(path: &Path) -> Usage {
        std::fs::read_to_string(path).map(|t| Usage::from_text(&t)).unwrap_or_default()
    }

    /// записать через временный файл с правами 0600 с самого начала (не «создали открытым, потом закрыли»)
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let tmp = path.with_extension("tmp");
        let _ = std::fs::remove_file(&tmp); // ignore-ok: test cleanup of a temp path
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
        f.write_all(self.to_text().as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86400;

    #[test]
    fn an_unused_key_has_no_boost_and_the_boost_has_a_ceiling() {
        let mut u = Usage::default();
        assert_eq!(u.boost("app:a", 1000), 0);
        for _ in 0..500 {
            u.record("app:a", 1000);
        }
        assert_eq!(u.boost("app:a", 1000), MAX_BOOST);
    }

    #[test]
    fn a_recent_pick_beats_an_old_one_with_the_same_count() {
        let mut u = Usage::default();
        let now = 100 * DAY;
        for _ in 0..5 {
            u.record("app:old", now - 90 * DAY);
            u.record("app:new", now - DAY);
        }
        assert!(u.boost("app:new", now) > u.boost("app:old", now));
        assert_eq!(u.top("app:", 1, now), vec!["app:new"]);
    }

    #[test]
    fn the_boost_grows_with_every_pick() {
        let mut u = Usage::default();
        u.record("sys:lock", 5);
        let one = u.boost("sys:lock", 5);
        for _ in 0..3 {
            u.record("sys:lock", 5);
        }
        assert!(u.boost("sys:lock", 5) > one && one > 0);
    }

    #[test]
    fn the_text_round_trips_and_broken_lines_are_skipped() {
        let mut u = Usage::default();
        u.record("app:a", 10);
        u.record("app:a", 20);
        u.record("win:b c", 30);
        let back = Usage::from_text(&u.to_text());
        assert_eq!(back, u);
        let messy = Usage::from_text("app:x\t2\t5\nbad line\napp:y\tNaN\t1\n\t1\t1\napp:z\t1\t1\textra\n");
        assert_eq!(messy.len(), 1);
    }

    #[test]
    fn keys_with_tabs_or_newlines_and_huge_keys_are_refused() {
        let mut u = Usage::default();
        u.record("a\tb", 1);
        u.record("a\nb", 1);
        u.record("", 1);
        u.record(&"x".repeat(MAX_KEY + 1), 1);
        assert!(u.is_empty());
    }

    #[test]
    fn the_oldest_keys_leave_first_and_the_store_stays_small() {
        let mut u = Usage::default();
        for i in 0..2000u64 {
            u.record(&format!("app:{i}"), i);
        }
        assert!(u.len() <= KEEP + KEEP / 4);
        assert!(u.boost("app:1999", 2000) > 0);
        assert_eq!(u.boost("app:0", 2000), 0);
    }

    #[test]
    fn forgetting_a_kind_leaves_the_others() {
        let mut u = Usage::default();
        u.record("file:/home/h/a", 1);
        u.record("app:a", 1);
        u.forget_prefix("file:");
        assert_eq!(u.len(), 1);
    }

    #[test]
    fn the_file_is_private_from_the_first_byte_and_replaced_whole() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("neri-usage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("search-usage.tsv");
        let mut u = Usage::default();
        u.record("app:a", 7);
        u.save(&p).unwrap();
        u.record("app:b", 8);
        u.save(&p).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(Usage::load(&p), u);
        assert!(!p.with_extension("tmp").exists());
        assert!(Usage::load(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&dir); // ignore-ok: test cleanup of a temp path
    }
}
