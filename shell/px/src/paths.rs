// Каталоги XDG и атомарная запись.

use std::path::{Path, PathBuf};

/// переменная XDG: пустая или относительная — как не заданная (так велит спецификация)
fn xdg(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// переменная окружения Neri; до переименования она называлась YAMI_*: старое имя читается, пока оно задано
pub fn env_os(name: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(name).or_else(|| name.strip_prefix("NERI_").and_then(|n| std::env::var_os(format!("YAMI_{n}"))))
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"))
}
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
}
pub fn state_dir() -> PathBuf {
    let d = xdg("XDG_STATE_HOME").unwrap_or_else(|| home().join(".local/state")).join("neri");
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
}
/// системные папки данных: XDG_DATA_DIRS (на NixOS там /run/current-system/sw/share и
/// share каждого пакета), без неё — /usr/local/share и /usr/share
pub fn data_dirs() -> Vec<PathBuf> {
    let v = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    std::env::split_paths(&v).filter(|p| p.is_absolute()).collect()
}

/// исполняемый файл в PATH
pub fn find_exe(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(name)).find(|p| std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false))
}

pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME").unwrap_or_else(|| home().join(".cache"))
}
/// папка XDG из ~/.config/user-dirs.dirs (PICTURES, DOWNLOAD…); равная домашней — как не заданная
pub fn xdg_dir(key: &str) -> Option<PathBuf> {
    let t = std::fs::read_to_string(config_dir().join("user-dirs.dirs")).ok()?;
    let home = home();
    for l in t.lines() {
        if let Some(v) = l.strip_prefix(&format!("XDG_{key}_DIR=")) {
            let v = v.trim().trim_matches('"').replace("$HOME", &home.to_string_lossy());
            let p = PathBuf::from(v);
            if p != home {
                return Some(p);
            }
        }
    }
    None
}

/// «Изображения» (XDG_PICTURES_DIR), иначе ~/Pictures
pub fn pictures() -> PathBuf {
    xdg_dir("PICTURES").unwrap_or_else(|| home().join("Pictures"))
}

/// путь из настроек или поля: «~» и «~/…» — от домашней папки
pub fn expand(p: &str) -> PathBuf {
    let p = p.trim();
    if p == "~" {
        return home();
    }
    p.strip_prefix("~/").map(|r| home().join(r)).unwrap_or_else(|| PathBuf::from(p))
}

/// путь для показа: домашняя папка — «~»
pub fn pretty(p: &Path) -> String {
    let h = home();
    if p == h {
        return "~".into();
    }
    match p.strip_prefix(&h) {
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

/// «естественное» сравнение имён: file2 < file10, без учёта регистра
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    // сортировки папок зовут это тысячи раз: числа — срезами строки (цифры ASCII), без выделений
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let (mut i, mut j) = (0, 0);
    loop {
        match (a[i..].chars().next(), b[j..].chars().next()) {
            (None, None) => return a.cmp(b),
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let (ei, ej) = (i + digits(&a[i..]), j + digits(&b[j..]));
                let (ta, tb) = (a[i..ei].trim_start_matches('0'), b[j..ej].trim_start_matches('0'));
                let o = ta.len().cmp(&tb.len()).then(ta.cmp(tb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
                (i, j) = (ei, ej);
            }
            (Some(x), Some(y)) => {
                let (lx, ly) = (x.to_lowercase().next().unwrap_or(x), y.to_lowercase().next().unwrap_or(y));
                if lx != ly {
                    return lx.cmp(&ly);
                }
                (i, j) = (i + x.len_utf8(), j + y.len_utf8());
            }
        }
    }
}

/// новый личный каталог для временных файлов: в $XDG_RUNTIME_DIR (он только наш) или в /tmp, с
/// правами 0700 и всегда новый — заготовка другого пользователя в /tmp со ссылками внутри
/// перенаправила бы наши записи в чужие файлы, а снимок экрана в /tmp иначе читали бы все
pub fn private_tmp(name: &str) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let base = xdg("XDG_RUNTIME_DIR").filter(|p| p.is_dir()).unwrap_or_else(std::env::temp_dir);
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let d = base.join(format!("{name}-{}-{n:08x}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&d)?;
    Ok(d)
}

/// всё своё у neri в одной папке, как у других шеллов: ~/.config/neri
pub fn neri_dir() -> PathBuf {
    config_dir().join("neri")
}

/// Neri раньше назывался yami: папки настроек, состояния, кэша и данных переезжают под новое имя. Вызывается один раз
/// в начале программы (шелл, службы, модули), не из поиска путей: тесты и разовые утилиты ничего не переносят.
/// Что уже есть под новым именем (ключ релизов в ~/.config/neri), остаётся как есть; пустая старая папка уходит
pub fn migrate_legacy() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let base = |v: &str, rel: &str| xdg(v).unwrap_or_else(|| home().join(rel));
        for root in [base("XDG_CONFIG_HOME", ".config"), base("XDG_STATE_HOME", ".local/state"), base("XDG_CACHE_HOME", ".cache"), base("XDG_DATA_HOME", ".local/share"), base("XDG_DATA_HOME", ".local/share").join("fonts")] {
            merge_dir(&root.join("yami"), &root.join("neri"));
        }
        // закреплённое в буфере обмена лежало в ~/.local/share/yami-clip
        let share = base("XDG_DATA_HOME", ".local/share");
        merge_dir(&share.join("yami-clip"), &share.join("neri-clip"));
    });
}

/// переносит содержимое `from` в `to`, не трогая то, что в `to` уже есть; пустую `from` убирает
pub fn merge_dir(from: &Path, to: &Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    if std::fs::create_dir_all(to).is_err() {
        return;
    }
    for e in rd.flatten() {
        let dst = to.join(e.file_name());
        let src = e.path();
        if !dst.exists() {
            let _ = std::fs::rename(&src, &dst);
        } else if src.is_dir() && dst.is_dir() {
            merge_dir(&src, &dst);
        }
    }
    let _ = std::fs::remove_dir(from);
}

/// настройки шелла: оттуда же приложения берут палитру, язык и анимации. До 3.0 файл лежал в
/// ~/.config/neri-shell.json: пока шелл его не перенёс, читается старый
pub fn shell_settings() -> PathBuf {
    let new = neri_dir().join("shell.json");
    let old = config_dir().join("yami-shell.json");
    if new.exists() || !old.exists() {
        new
    } else {
        old
    }
}

/// файл настроек модуля в ~/.config/neri (`files` → files.json); старый ~/.config/neri-<имя>.json
/// переезжает туда при первом обращении
pub fn module_settings(name: &str) -> PathBuf {
    let new = neri_dir().join(format!("{name}.json"));
    let old = config_dir().join(format!("yami-{name}.json"));
    if !new.exists() && old.exists() {
        let _ = std::fs::create_dir_all(neri_dir());
        if std::fs::rename(&old, &new).is_err() {
            return old;
        }
    }
    new
}

/// общий вид всех модулей neri (look.rs); NERI_STYLE — другой файл (проверки, разовый запуск)
pub fn style_file() -> PathBuf {
    match env_os("NERI_STYLE") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => neri_dir().join("style.json"),
    }
}

/// вид отдельного модуля, поверх общего: только те ключи, что отличаются
pub fn style_app_file(app: &str) -> PathBuf {
    neri_dir().join(format!("style.{app}.json"))
}

/// свой бинарь: после обновления старый файл удалён («… (deleted)») — берём новый по тому же пути
pub fn self_exe() -> PathBuf {
    let Some(p) = std::fs::read_link("/proc/self/exe").ok().or_else(|| std::env::current_exe().ok()) else { return PathBuf::from("neri-shell") };
    let s = p.to_string_lossy();
    PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s))
}

/// процессы этого пользователя по имени программы (последняя часть argv[0]) и, если задан, аргументу
/// среди остальных; процессы других пользователей и зомби (cmdline пуст) не попадают
pub fn pids(exe: &str, arg: &str) -> Vec<u32> {
    use std::os::unix::fs::MetadataExt;
    let Ok(rd) = std::fs::read_dir("/proc") else { return vec![] };
    // SAFETY: getuid takes no arguments and cannot fail.
    let me = unsafe { libc::getuid() };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        // cmdline чужих процессов читается всем: владелец папки /proc/PID — их uid
        .filter(|pid| std::fs::metadata(format!("/proc/{pid}")).is_ok_and(|m| m.uid() == me))
        .filter(|pid| {
            let c = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let mut parts = c.split(|b| *b == 0);
            let first = parts.next().unwrap_or_default();
            first.rsplit(|b| *b == b'/').next() == Some(exe.as_bytes()) && (arg.is_empty() || parts.any(|p| p == arg.as_bytes()))
        })
        .collect()
}

/// файл, путь к которому дал чужой процесс (уведомление, плеер), читаем с потолком: /dev/zero,
/// fifo или гигантский файл не съедят память и не подвесят нить. Не обычный файл — None.
pub fn read_capped(p: &Path, max: u64) -> Option<Vec<u8>> {
    read_capped_with(p, max, 0)
}

/// то же, но сам файл не может быть ссылкой (O_NOFOLLOW): файлы из папки, которую пишет другой
/// пользователь (вид для экрана входа), — ссылка на чужой файл не прочтётся с нашими правами
pub fn read_capped_nofollow(p: &Path, max: u64) -> Option<Vec<u8>> {
    read_capped_with(p, max, libc::O_NOFOLLOW)
}

fn read_capped_with(p: &Path, max: u64, flags: i32) -> Option<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let m = if flags & libc::O_NOFOLLOW != 0 { std::fs::symlink_metadata(p) } else { std::fs::metadata(p) };
    if !m.ok()?.is_file() {
        return None;
    }
    // O_NONBLOCK: если файл подменили на fifo между проверкой и открытием, open не повиснет
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | flags).open(p).ok()?;
    let m = f.metadata().ok()?;
    if !m.is_file() || m.len() > max {
        return None;
    }
    let mut v = Vec::with_capacity(m.len() as usize);
    f.take(max).read_to_end(&mut v).ok()?;
    Some(v)
}

/// уборка кеша (миниатюры, позиции плеера): не чаще раза в сутки (метка `.tidy` в самой папке)
/// удаляет файлы старше `days` дней по времени изменения, а если папка всё равно больше
/// `max_bytes` — самые старые, пока не влезет. Вложенные папки не трогаются. Зовётся из нити
pub fn tidy(dir: &Path, days: u64, max_bytes: u64) {
    use std::time::{Duration, SystemTime};
    let now = SystemTime::now();
    let stamp = dir.join(".tidy");
    let fresh = std::fs::metadata(&stamp).and_then(|m| m.modified()).map(|t| now.duration_since(t).unwrap_or_default() < Duration::from_secs(86_400)).unwrap_or(false);
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    if fresh {
        return;
    }
    let _ = std::fs::write(&stamp, b"");
    let old = now - Duration::from_secs(days * 86_400);
    let mut kept: Vec<(SystemTime, u64, PathBuf)> = vec![];
    for e in rd.flatten() {
        let Ok(m) = e.metadata() else { continue };
        if !m.is_file() || e.file_name() == ".tidy" {
            continue;
        }
        let t = m.modified().unwrap_or(now);
        // недописанное (запись оборвалась, см. icons::thumb_tmp) — старше суток уже не допишется
        let part = e.file_name().to_str().is_some_and(|n| n.ends_with(".part"));
        if t < old || (part && now.duration_since(t).unwrap_or_default() > Duration::from_secs(86_400)) {
            let _ = std::fs::remove_file(e.path());
        } else {
            kept.push((t, m.len(), e.path()));
        }
    }
    let mut total: u64 = kept.iter().map(|k| k.1).sum();
    if total <= max_bytes {
        return;
    }
    kept.sort_by_key(|k| k.0);
    for (_, len, p) in kept {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}

/// the login name of a user id, by `getpwuid_r` (the plain `getpwuid` returns a pointer into a static buffer that two threads overwrite);
/// None: no such user, or the name cannot be read (K-18, F-56)
pub fn user_name_of(uid: u32) -> Option<std::ffi::CString> {
    let mut buf = vec![0u8; 1024];
    loop {
        // SAFETY: passwd and result are ours; getpwuid_r writes strings only into `buf` (its length is passed) and sets `result` to
        // &pwd or null; the name is copied out before `buf` goes away
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: `pwd`, `result` and `buf` are ours and alive for the call; `buf.len()` is passed, so getpwuid_r writes only inside it; `result` and the return code are checked below.
        let rc = unsafe { libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr() as *mut libc::c_char, buf.len(), &mut result) };
        if rc == libc::ERANGE && buf.len() < 1 << 20 {
            let n = buf.len() * 2;
            buf.resize(n, 0);
            continue;
        }
        if rc != 0 || result.is_null() || pwd.pw_name.is_null() {
            return None;
        }
        // SAFETY: pw_name points into `buf`, NUL-terminated by getpwuid_r
        return Some(unsafe { std::ffi::CStr::from_ptr(pwd.pw_name) }.to_owned());
    }
}

/// запись через временный файл: читатель никогда не увидит половину. Файл и папка сбрасываются на диск
/// (после сбоя питания остаётся старое или новое целиком, не пустой файл); имя временного файла своё у каждой
/// записи (шелл и `neri config set` не затирают друг у друга общий); при ошибке временный файл не остаётся
pub fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic_mode(path, text, if private_place(path) { Some(0o600) } else { None })
}

/// SE-3: the JSON files that lie directly in Neri's own config and state folders (settings, module settings, install record, marks) are only for
/// their owner, whichever program writes them; scripts, niri parts and anything in a sub-folder keep the normal mode
pub fn private_place(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "json") && path.parent().is_some_and(|d| d == neri_dir() || d == state_dir())
}

/// SE-3: the same write for a file only its owner should read (settings, the last good copy, pending reverts): created with mode 0600, and an
/// existing one that is wider is tightened even when the text did not change
pub fn write_atomic_private(path: &Path, text: &str) -> std::io::Result<()> {
    write_atomic_mode(path, text, Some(0o600))
}

fn write_atomic_mode(path: &Path, text: &str, mode: Option<u32>) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::sync::atomic::{AtomicU32, Ordering};
    if std::fs::read_to_string(path).map(|t| t == text).unwrap_or(false) {
        if let (Some(m), Ok(meta)) = (mode, std::fs::metadata(path)) {
            if meta.permissions().mode() & 0o777 & !m != 0 {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(m))?;
            }
        }
        return Ok(());
    }
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(dir)?;
    static N: AtomicU32 = AtomicU32::new(0);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = dir.join(format!(".{name}.{}.{}.tmp~", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let put = || -> std::io::Result<()> {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        if let Some(m) = mode {
            o.mode(m);
        }
        let mut f = o.open(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)?;
        // сама перестановка записана в папке: без этого после сбоя питания может вернуться старое имя
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    };
    let r = put();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Разбор JSON-настроек, прощающий ошибки: ключ с негодным значением берётся по умолчанию, а не
/// весь файл (правят руками по ключу — одна опечатка не сбрасывает остальное). Неизвестные
/// ключи пропускаются. Не JSON вовсе — значения по умолчанию.
pub fn lenient_json<T: serde::de::DeserializeOwned + serde::Serialize + Default>(text: &str) -> T {
    if let Ok(v) = serde_json::from_str::<T>(text) {
        return v;
    }
    let Some(user) = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| v.as_object().cloned()) else { return T::default() };
    let mut base = serde_json::to_value(T::default()).unwrap_or_default();
    for (k, x) in user {
        let mut one = base.clone();
        one[&k] = x.clone();
        if serde_json::from_value::<T>(one).is_ok() {
            base[&k] = x;
        } else {
            eprintln!("bad value for {k}, default used");
        }
    }
    serde_json::from_value(base).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    // SE-3: Neri's own JSON files are private, the rest is not
    #[test]
    fn private_place_covers_only_neris_own_json_files() {
        assert!(private_place(&neri_dir().join("shell.json")));
        assert!(private_place(&state_dir().join("install.json")));
        assert!(!private_place(&neri_dir().join("niri/binds.kdl")), "a niri part keeps the normal mode");
        assert!(!private_place(&neri_dir().join("scripts/clock.sh")), "a script keeps the normal mode (it may need to be executable)");
        assert!(!private_place(&neri_dir().join("themes/a.json")), "a sub-folder keeps the normal mode");
        assert!(!private_place(Path::new("/tmp/shell.json")));
    }

    use super::{natural, neri_dir, private_place, private_tmp, state_dir, tidy, user_name_of, write_atomic};
    use std::path::Path;
    use std::cmp::Ordering::*;

    #[test]
    fn natural_order() {
        let mut v = ["ep10.mkv", "Ep2.mkv", "ep1.mkv", "ep02b.mkv", "ёж 3", "ёж 20", "a"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["a", "ep1.mkv", "Ep2.mkv", "ep02b.mkv", "ep10.mkv", "ёж 3", "ёж 20"]);
        assert_eq!(natural("file007", "file7"), "file007".cmp("file7"));
        assert_eq!(natural("x99999999999999999999999", "x100000000000000000000000"), Less);
        assert_eq!(natural("A", "a"), Less);
    }

    #[test]
    fn tidy_ages_and_caps() {
        use std::time::{Duration, SystemTime};
        let d = private_tmp("tidy-test").unwrap();
        let put = |name: &str, len: usize, age_days: u64| {
            let p = d.join(name);
            std::fs::write(&p, vec![0u8; len]).unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(SystemTime::now() - Duration::from_secs(age_days * 86_400)).unwrap();
        };
        put("old", 10, 200);
        put("mid", 100, 50);
        put("new", 100, 1);
        put("x.123.part", 1, 2);
        std::fs::create_dir(d.join("sub")).unwrap();
        tidy(&d, 120, 150);
        // недописанное старше суток — тоже
        assert!(!d.join("x.123.part").exists());
        // старше 120 дней — прочь; потом самые старые, пока не влезет в 150 байт; папки не трогаются
        assert!(!d.join("old").exists());
        assert!(!d.join("mid").exists());
        assert!(d.join("new").exists() && d.join("sub").is_dir());
        // второй раз за сутки — ничего не делает
        put("again", 10, 300);
        tidy(&d, 120, 150);
        assert!(d.join("again").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn write_atomic_is_whole_unique_and_leaves_nothing_behind() {
        let d = private_tmp("atomic-test").unwrap();
        let f = d.join("a/b/state.json");
        write_atomic(&f, "one").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "one");
        // same text: nothing to do
        write_atomic(&f, "one").unwrap();
        write_atomic(&f, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        // no temporary file stays next to it
        let left: Vec<_> = std::fs::read_dir(f.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, vec!["state.json".to_string()], "left: {left:?}");
        // many writers at once: every one lands whole, no shared temporary name
        let hs: Vec<_> = (0..8).map(|i| { let f = f.clone(); std::thread::spawn(move || { for n in 0..20 { write_atomic(&f, &format!("writer {i} round {n} {}", "x".repeat(4000))).unwrap(); } }) }).collect();
        for h in hs { h.join().unwrap(); }
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.starts_with("writer ") && t.ends_with(&"x".repeat(4000)), "torn: {}", &t[..t.len().min(40)]);
        let left = std::fs::read_dir(f.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "temporary files left behind");
        // a failure says so and leaves no temporary file: the destination is a directory
        let dd = d.join("a/dir");
        std::fs::create_dir_all(dd.join("inside")).unwrap();
        assert!(write_atomic(&dd, "x").is_err());
        let names: Vec<_> = std::fs::read_dir(d.join("a")).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().all(|n| !n.ends_with(".tmp~")), "left: {names:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_user_id_gives_a_name_and_nonsense_gives_none() {
        // SAFETY: getuid has no arguments and cannot fail
        let me = user_name_of(unsafe { libc::getuid() }).expect("the current user is in the passwd database");
        assert!(!me.to_bytes().is_empty());
        assert_eq!(user_name_of(0).map(|n| n.to_bytes().to_vec()), Some(b"root".to_vec()));
        assert!(user_name_of(4_000_000_123).is_none());
        // from several threads at once, each gets its own answer (the old getpwuid shared one buffer)
        let hs: Vec<_> = (0..8).map(|_| std::thread::spawn(|| (user_name_of(0).unwrap().to_bytes().to_vec(), unsafe { user_name_of(libc::getuid()) }.unwrap().to_bytes().to_vec()))).collect();
        for h in hs {
            let (a, b) = h.join().unwrap();
            assert_eq!(a, b"root");
            assert!(!b.is_empty());
        }
    }
}
