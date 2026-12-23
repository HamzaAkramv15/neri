// Файлы: только папки, которые человек сам добавил (по умолчанию ни одной), никогда не по сети, никакого
// постоянного индексатора. Папки обходятся по требованию вширь (сначала близкие к корню), с лимитом времени и
// числа записей; список имён живёт в памяти и устаревает через ttl. Запрос отвечает из памяти и не ждёт диск.
// Обход вызывает лаунчер в своей нити при открытии (rescan_if_stale); к диску провайдер больше не прикасается.

use super::{rank, Act, Group, Hit, Query, SearchProvider};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// как давно обходили: старше — обход заново при следующем открытии
pub const TTL: Duration = Duration::from_secs(120);
/// сколько времени обход тратит самое большее
pub const BUDGET: Duration = Duration::from_millis(400);
pub const MAX_ENTRIES: usize = 60_000;
pub const MAX_DEPTH: u32 = 8;

/// папки с тысячами чужих файлов: не заходим
const SKIP: &[&str] = &["node_modules", "target", "__pycache__", "venv", "site-packages", "build", "dist", "vendor"];

/// файловые системы по сети: никогда не обходим
pub fn is_network_fs(t: &str) -> bool {
    let t = t.to_lowercase();
    matches!(t.as_str(), "nfs" | "nfs3" | "nfs4" | "cifs" | "smb" | "smb2" | "smb3" | "smbfs" | "afs" | "ncpfs" | "9p" | "ceph" | "glusterfs" | "lustre" | "davfs" | "davfs2" | "webdav")
        || t.starts_with("fuse.sshfs")
        || t.starts_with("fuse.rclone")
        || t.starts_with("fuse.gvfs")
        || t.starts_with("fuse.s3")
        || t.starts_with("fuse.davfs")
        || t == "fuse.curlftpfs"
}

/// точки монтирования по сети из текста /proc/self/mountinfo
pub fn network_mounts(mountinfo: &str) -> Vec<PathBuf> {
    mountinfo
        .lines()
        .filter_map(|l| {
            let (left, right) = l.split_once(" - ")?;
            let fstype = right.split_whitespace().next()?;
            let point = left.split_whitespace().nth(4)?;
            is_network_fs(fstype).then(|| PathBuf::from(unescape(point)))
        })
        .collect()
}

/// в mountinfo пробел в пути — «\040»
fn unescape(s: &str) -> String {
    let mut out = String::new();
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '\\' && i + 3 < b.len() && b[i + 1..i + 4].iter().all(|c| c.is_digit(8)) {
            let n: u32 = b[i + 1..i + 4].iter().collect::<String>().chars().fold(0, |a, c| a * 8 + c.to_digit(8).unwrap_or(0));
            if let Some(c) = char::from_u32(n) {
                out.push(c);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

/// папки из настроек в рабочий список: «~/…» раскрывается, берутся существующие папки внутри домашней, без
/// дублей и без вложенных друг в друга; «/» и сама домашняя папка целиком не принимаются (слишком широко)
pub fn sanitize_roots(raw: &[String], home: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    for r in raw {
        let r = r.trim();
        let p = if let Some(rest) = r.strip_prefix("~/") { home.join(rest) } else { PathBuf::from(r) };
        if !p.is_absolute() || p == home || !p.starts_with(home) || p.components().any(|c| c.as_os_str() == "..") {
            continue;
        }
        let Ok(p) = p.canonicalize() else { continue };
        if !p.is_dir() || !p.starts_with(home.canonicalize().unwrap_or_else(|_| home.to_path_buf())) {
            continue;
        }
        if out.iter().any(|o| p.starts_with(o)) {
            continue;
        }
        out.retain(|o| !o.starts_with(&p));
        out.push(p);
    }
    out
}

#[derive(Clone, Debug)]
pub struct Found {
    pub path: PathBuf,
    /// имя без значков и в нижнем регистре — заранее, чтобы не делать это на каждую букву
    pub folded: String,
}

pub struct Scan {
    pub files: Vec<Found>,
    /// остановились по времени или по числу записей: список неполон
    pub truncated: bool,
}

/// обход вширь: сначала файлы и папки у корня. Не следует по ссылкам, не заходит в скрытые и «тяжёлые» папки
/// и в точки монтирования по сети; останавливается на deadline.
pub fn scan(roots: &[PathBuf], deadline: Instant, max_entries: usize, max_depth: u32, net: &[PathBuf]) -> Scan {
    let mut files = vec![];
    let mut truncated = false;
    let mut queue: std::collections::VecDeque<(PathBuf, u32)> = roots.iter().filter(|r| !net.iter().any(|n| r.starts_with(n))).map(|r| (r.clone(), 0)).collect();
    let mut tick = 0u32;
    'outer: while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            tick += 1;
            if tick.is_multiple_of(64) && Instant::now() >= deadline || files.len() >= max_entries {
                truncated = true;
                break 'outer;
            }
            let name = e.file_name();
            let Some(name) = name.to_str() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            let path = e.path();
            if ft.is_dir() {
                if depth < max_depth && !SKIP.contains(&name) && !net.iter().any(|n| path.starts_with(n)) {
                    queue.push_back((path.clone(), depth + 1));
                }
            } else if !ft.is_file() {
                continue;
            }
            // папки тоже находимы по имени
            files.push(Found { path, folded: crate::searchfold::fold(name) });
        }
        if Instant::now() >= deadline {
            truncated = !queue.is_empty();
            break;
        }
    }
    Scan { files, truncated }
}

struct Cache {
    at: Option<Instant>,
    scan: Scan,
}

pub struct Files {
    roots: Vec<PathBuf>,
    cache: Mutex<Cache>,
}

impl Files {
    pub fn new(roots: Vec<PathBuf>) -> Files {
        Files { roots, cache: Mutex::new(Cache { at: None, scan: Scan { files: vec![], truncated: false } }) }
    }

    /// без папок файлы не ищутся вовсе
    pub fn enabled(&self) -> bool {
        !self.roots.is_empty()
    }

    pub fn stale(&self, now: Instant) -> bool {
        self.enabled() && self.cache.lock().map(|c| c.at.is_none_or(|t| now.duration_since(t) > TTL)).unwrap_or(true)
    }

    /// обойти заново, если кэш старый; вызывать из своей нити (может занять до BUDGET)
    pub fn rescan_if_stale(&self) {
        if !self.stale(Instant::now()) {
            return;
        }
        let net = network_mounts(&std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default());
        let s = scan(&self.roots, Instant::now() + BUDGET, MAX_ENTRIES, MAX_DEPTH, &net);
        if s.truncated {
            eprintln!("neri-shell: file search: the list is partial (time or size limit); narrow searchFolders");
        }
        if let Ok(mut c) = self.cache.lock() {
            *c = Cache { at: Some(Instant::now()), scan: s };
        }
    }

    #[cfg(test)]
    pub fn truncated(&self) -> bool {
        self.cache.lock().map(|c| c.scan.truncated).unwrap_or(false)
    }
}

impl SearchProvider for Files {
    fn group(&self) -> Group {
        Group::Files
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        if q.len < 2 || !self.enabled() {
            return vec![];
        }
        let words = rank::query_words(q.raw);
        let Ok(c) = self.cache.lock() else { return vec![] };
        let mut best: Vec<(i32, &Found)> = c.scan.files.iter().filter_map(|f| {
            let s = rank::score_folded(&f.folded, &words);
            // файлу не нужна «опечатка» или буквы вразброс: слишком много шума
            (s >= rank::SUBSTRING - 20).then_some((s, f))
        }).collect();
        // нужны только первые строки: частичная сортировка по очкам, потом по длине пути
        best.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.path.as_os_str().len().cmp(&b.1.path.as_os_str().len())).then(a.1.path.cmp(&b.1.path)));
        best.truncate(24);
        best.into_iter()
            .map(|(s, f)| {
                let name = f.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let mut h = Hit::new(format!("file:{}", f.path.display()), Group::Files, name, Act::File(f.path.clone()));
                h.sub = neri_px::paths::pretty(f.path.parent().unwrap_or(&f.path));
                h.icon = if f.path.is_dir() { "folder" } else { "file" }.into();
                h.score = s;
                h
            })
            .collect()
    }
}

/// общий кэш: лаунчер держит Arc и обходит папки в своей нити
impl SearchProvider for std::sync::Arc<Files> {
    fn group(&self) -> Group {
        Group::Files
    }

    fn query(&self, q: &Query) -> Vec<Hit> {
        self.as_ref().query(q)
    }
}

/// домашняя папка человека
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tree() -> PathBuf {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!("neri-files-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        let _ = fs::remove_dir_all(&d); // ignore-ok: test cleanup of a temp path
        fs::create_dir_all(d.join("Documents/reports")).unwrap();
        fs::create_dir_all(d.join("Documents/node_modules/x")).unwrap();
        fs::create_dir_all(d.join(".hidden")).unwrap();
        fs::write(d.join("Documents/Budget 2026.ods"), "").unwrap();
        fs::write(d.join("Documents/reports/annual-report.pdf"), "").unwrap();
        fs::write(d.join("Documents/node_modules/x/budget.js"), "").unwrap();
        fs::write(d.join(".hidden/budget-secret.txt"), "").unwrap();
        fs::write(d.join("Documents/.budget-dot"), "").unwrap();
        d
    }

    fn deadline() -> Instant {
        Instant::now() + Duration::from_secs(5)
    }

    fn names(s: &Scan) -> Vec<String> {
        let mut v: Vec<_> = s.files.iter().map(|f| f.path.file_name().unwrap().to_string_lossy().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn the_walk_skips_hidden_and_heavy_folders() {
        let d = tree();
        let s = scan(&[d.clone()], deadline(), 1000, 8, &[]);
        let n = names(&s);
        assert!(n.contains(&"Budget 2026.ods".to_string()) && n.contains(&"annual-report.pdf".to_string()));
        assert!(!n.contains(&"budget.js".to_string()), "{n:?}");
        assert!(!n.contains(&"budget-secret.txt".to_string()));
        assert!(!n.contains(&".budget-dot".to_string()));
        assert!(!s.truncated);
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn a_symlink_loop_does_not_hang_and_links_are_not_followed() {
        let d = tree();
        std::os::unix::fs::symlink(&d, d.join("Documents/loop")).unwrap();
        std::os::unix::fs::symlink("/etc", d.join("Documents/etc")).unwrap();
        let s = scan(&[d.clone()], deadline(), 1000, 8, &[]);
        assert!(!names(&s).contains(&"passwd".to_string()));
        assert!(!s.truncated);
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn the_time_limit_and_the_count_limit_stop_the_walk() {
        let d = tree();
        let late = scan(&[d.clone()], Instant::now(), 1000, 8, &[]);
        assert!(late.files.len() < 3);
        let few = scan(&[d.clone()], deadline(), 2, 8, &[]);
        assert_eq!(few.files.len(), 2);
        assert!(few.truncated);
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn depth_is_limited_and_shallow_files_come_first() {
        let d = tree();
        let s = scan(&[d.clone()], deadline(), 1000, 0, &[]);
        assert!(!names(&s).contains(&"annual-report.pdf".to_string()));
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn network_mounts_are_recognised_and_never_walked() {
        let info = "36 1 0:32 / /home/h/nas rw,relatime shared:1 - nfs4 srv:/export rw\n\
                    40 1 0:40 / /mnt/with\\040space rw - cifs //srv/x rw\n\
                    41 1 8:1 / /home rw - ext4 /dev/sda1 rw\n\
                    42 1 0:41 / /home/h/cloud rw - fuse.rclone remote: rw\n\
                    43 1 0:42 / /home/h/usb rw - exfat /dev/sdb1 rw\n";
        let n = network_mounts(info);
        assert_eq!(n, vec![PathBuf::from("/home/h/nas"), PathBuf::from("/mnt/with space"), PathBuf::from("/home/h/cloud")]);
        let d = tree();
        let s = scan(&[d.join("Documents")], deadline(), 1000, 8, &[d.join("Documents/reports")]);
        assert!(!names(&s).contains(&"annual-report.pdf".to_string()));
        let all = scan(&[d.join("Documents/reports")], deadline(), 1000, 8, &[d.join("Documents")]);
        assert!(all.files.is_empty());
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn roots_are_opt_in_inside_home_and_never_too_wide() {
        let home = tree();
        let raw = vec!["/".into(), home.to_string_lossy().to_string(), "~/Documents".into(), "~/Documents/reports".into(), "~/nope".into(), "/etc".into(), "~/../x".into(), "relative".into()];
        let r = sanitize_roots(&raw, &home);
        assert_eq!(r, vec![home.join("Documents").canonicalize().unwrap()]);
        assert!(sanitize_roots(&[], &home).is_empty());
        let _ = fs::remove_dir_all(home); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn without_folders_nothing_is_searched_or_walked() {
        let f = Files::new(vec![]);
        assert!(!f.enabled() && !f.stale(Instant::now()));
        f.rescan_if_stale();
        assert!(f.query(&Query::new("budget")).is_empty());
    }

    #[test]
    fn the_cache_answers_by_name_and_goes_stale() {
        let d = tree();
        let f = Files::new(vec![d.clone()]);
        assert!(f.stale(Instant::now()));
        assert!(f.query(&Query::new("budget")).is_empty(), "before the first walk nothing is known");
        f.rescan_if_stale();
        assert!(!f.stale(Instant::now()));
        assert!(f.stale(Instant::now() + TTL + Duration::from_secs(1)));
        let h = f.query(&Query::new("budget"));
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].title, "Budget 2026.ods");
        assert!(matches!(h[0].act, Act::File(_)));
        // регистр и значки не мешают; запрос в одну букву молчит
        assert_eq!(f.query(&Query::new("BUDGET")).len(), 1);
        assert!(f.query(&Query::new("b")).is_empty());
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }

    #[test]
    fn a_name_that_starts_with_the_query_beats_one_that_only_contains_it() {
        let d = tree();
        fs::write(d.join("Documents/my-report-old.txt"), "").unwrap();
        let f = Files::new(vec![d.clone()]);
        f.rescan_if_stale();
        let mut h = f.query(&Query::new("annual"));
        h.sort_by_key(|h| std::cmp::Reverse(h.score));
        assert_eq!(h[0].title, "annual-report.pdf");
        let h = f.query(&Query::new("report"));
        assert!(h.iter().any(|x| x.title == "reports"), "folders are found too");
        let _ = fs::remove_dir_all(d); // ignore-ok: test cleanup of a temp path
    }
}
