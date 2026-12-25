// Установка и откат обновлений: процесс `neri update apply | to | rollback` (отдельно от шелла),
// его замок, прогресс в update.log, копии прежних бинарей, снимок настроек перед переходом на
// более старый выпуск, возвращение шелла после.

use crate::update::*;
use crate::config::Settings;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

// ── установка и откат (процесс `neri update apply`, отдельно от шелла) ─────
/// замок: две установки сразу не пойдут
/// файл держится открытым, пока жив замок: закрытие снимает flock
pub struct Lock(#[allow(dead_code)] std::fs::File);
pub fn lock() -> Option<Lock> {
    use std::os::unix::io::AsRawFd;
    let p = neri_px::paths::cache_dir().join("neri/update.lock");
    crate::config::mkdirs(p.parent()?);
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(p).ok()?;
    // SAFETY: flock на своём открытом файле; снимается при закрытии
    (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(Lock(f))
}

/// шаг установки: в терминал и в шелл (вкладка показывает, где мы)
pub(crate) fn progress(s: &str) {
    println!("  ▪ {s}");
    let _ = crate::ipc::send(&format!("update-progress {s}"));
}

/// последние строки update.log (без цветов и пустых) и размер файла; читается только хвост
pub fn log_tail() -> (Vec<String>, u64) {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(log_path()) else { return (vec![], 0) };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let from = len.saturating_sub(16 * 1024);
    let mut buf = vec![];
    if f.seek(SeekFrom::Start(from)).is_err() || f.take(16 * 1024).read_to_end(&mut buf).is_err() {
        return (vec![], len);
    }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text.lines().skip(usize::from(from > 0)).map(|l| strip_ansi(l).trim().to_string()).filter(|l| !l.is_empty()).collect();
    let keep = lines.len().saturating_sub(40);
    lines.drain(..keep);
    (lines, len)
}

/// «[3/8] шаг» → (3, 8) и текст без счётчика
pub fn step_of(s: &str) -> (Option<(u32, u32)>, &str) {
    let Some(rest) = s.strip_prefix('[') else { return (None, s) };
    let Some((nums, text)) = rest.split_once(']') else { return (None, s) };
    let Some((k, n)) = nums.split_once('/') else { return (None, s) };
    match (k.trim().parse(), n.trim().parse()) {
        (Ok(k), Ok(n)) if n > 0 => (Some((k, n)), text.trim()),
        _ => (None, s),
    }
}

/// every program the installer puts in the bin folder: all of them go to the rollback point and come back from it (a program missing
/// here stayed at the NEW version after a rollback, next to an old shell)
pub(crate) const BINS: [&str; 11] = ["neri-shell", "neri-setup", "neri-files", "neri-view", "neri-calc", "neri-play", "neri-shot", "neri-monitor", "neri-agents", "neri-game", "neri-updates"];

/// Copies the programs from one folder to another in two phases: first every file is copied under a temporary name (a full disk or a
/// read error stops here and nothing in `to` has changed yet), then the names are swapped by rename (a running program is replaced
/// whole, never rewritten). A program that is not in `from` is left alone in `to`.
pub(crate) fn copy_bins(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::new();
    for b in BINS {
        let src = from.join(b);
        if src.exists() {
            let tmp = to.join(format!(".{b}.new"));
            if let Err(e) = std::fs::copy(&src, &tmp) {
                for (t, _) in &staged {
                    crate::config::rm_file(t);
                }
                crate::config::rm_file(&tmp);
                return Err(e);
            }
            staged.push((tmp, to.join(b)));
        }
    }
    for (tmp, dst) in staged {
        std::fs::rename(tmp, dst)?;
    }
    Ok(())
}

/// журнал решений «поставить, хотя подпись не прошла»: время, версия, коммит, что именно не сошлось, как было решено
pub fn overrides_path() -> std::path::PathBuf {
    neri_px::paths::state_dir().join("update-overrides.log")
}

/// строка журнала (отдельно от записи в файл — чтобы проверять)
pub fn override_line(at: u64, i: &Info, policy: &str, how: &str) -> String {
    format!("{at}\tversion={}\tcommit={}\tsignature={}\tpolicy={policy}\tdecided={how}\n", i.latest, i.target, i.sig)
}

/// K-05: a decision to install against a failed signature check is written down BEFORE the install; if it cannot be written the install
/// does not happen (the message above promises the record)
fn record_override(i: &Info, policy: &str, how: &str) -> Result<(), String> {
    use std::io::Write;
    let p = overrides_path();
    let r = (|| {
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&p)?;
        f.write_all(override_line(now(), i, policy, how).as_bytes())?;
        f.sync_all()
    })();
    r.map_err(|e| crate::tf!("не удалось записать решение об установке без подписи ({}): {}", "the decision to install without a verified signature could not be recorded ({}): {}", "a decisão de instalar sem assinatura verificada não pôde ser registrada ({}): {}", p.display(), e))
}

/// поставить найденное обновление; Err — почему нет
pub fn apply(set: &Settings, force: bool) -> Result<String, String> {
    require_enabled()?;
    let Some(_l) = lock() else { return Err(crate::tf!("обновление уже идёт", "an update is already running", "uma atualização já está em andamento")) };
    progress(&crate::tf!("проверяю, что нового", "checking what is new", "verificando novidades"));
    let i = check(set);
    if !i.err.is_empty() {
        return Err(i.err);
    }
    if !i.available {
        return Ok(crate::tf!("уже свежее: {}", "already up to date: {}", "já está atualizado: {}", installed().version));
    }
    if force && !i.sig_ok(&set.update_verify) {
        // сознательное решение человека: говорим, что не сошлось, и записываем его
        progress(&crate::tf!("ставлю без подтверждённой подписи ({}): решение записано в {}", "installing without a verified signature ({}): the decision is recorded in {}", "instalando sem assinatura verificada ({}): decisão registrada em {}", sig_text(&i.sig), neri_px::paths::pretty(&overrides_path())));
        record_override(&i, &set.update_verify, "apply --force")?;
    }
    if !force && !i.sig_ok(&set.update_verify) {
        return Err(crate::tf!("{} — не ставлю (настройки → обновления → подписи)", "{}: not installing (settings → updates → signatures)", "{}: não será instalado (configurações → atualizações → assinaturas)", sig_text(&i.sig)));
    }
    build_install(&i)?;
    Ok(crate::tf!("установлено: {}", "installed: {}", "instalado: {}", i.latest))
}

/// перейти на выбранный выпуск (тег vX.Y.Z или X.Y.Z), старее или новее установленного.
/// Ставится только то, что проходит правило подписей, как и обычное обновление
pub fn install_tag(set: &Settings, want: &str, force: bool) -> Result<String, String> {
    require_enabled()?;
    let Some(_l) = lock() else { return Err(crate::tf!("обновление уже идёт", "an update is already running", "uma atualização já está em andamento")) };
    let tag = format!("v{}", want.trim().trim_start_matches('v'));
    if ver(&tag).is_empty() || !tag[1..].chars().all(|c| c.is_ascii_digit() || c == '.') {
        return Err(crate::tf!("нет такой версии: {}", "no such version: {}", "versão inexistente: {}", want));
    }
    progress(&crate::tf!("ищу {}", "looking for {}", "procurando {}", tag));
    let st = installed();
    let dir = ensure_clone(set, &st)?;
    fetch_release_refs(&dir)?;
    let Ok(target) = git(&dir, &["rev-parse", "-q", "--verify", &format!("refs/tags/{tag}^{{commit}}")]) else {
        return Err(crate::tf!("нет такой версии: {}", "no such version: {}", "versão inexistente: {}", tag));
    };
    let known = has_commit(&dir, &st.commit);
    let mut i = Info { latest: tag[1..].to_string(), reference: tag.clone(), target, available: true, at: now(), ..Default::default() };
    i.sig = verify(&dir, &st, known, &set.update_verify, "verify-tag", &tag_ref(&tag));
    if force && !i.sig_ok(&set.update_verify) {
        // сознательное решение человека: говорим, что не сошлось, и записываем его
        progress(&crate::tf!("ставлю без подтверждённой подписи ({}): решение записано в {}", "installing without a verified signature ({}): the decision is recorded in {}", "instalando sem assinatura verificada ({}): decisão registrada em {}", sig_text(&i.sig), neri_px::paths::pretty(&overrides_path())));
        record_override(&i, &set.update_verify, "to --force")?;
    }
    if !force && !i.sig_ok(&set.update_verify) {
        return Err(crate::tf!("{} — не ставлю (настройки → обновления → подписи)", "{}: not installing (settings → updates → signatures)", "{}: não será instalado (configurações → atualizações → assinaturas)", sig_text(&i.sig)));
    }
    if st.commit == i.target {
        return Ok(crate::tf!("{} уже стоит", "{} is already installed", "{} já está instalado", tag));
    }
    build_install(&i)?;
    Ok(crate::tf!("установлено: {}", "installed: {}", "instalado: {}", i.latest))
}

/// аргументы `snapper create` для снимка перед обновлением до `to`
pub(crate) fn snapshot_args(to: &str) -> Vec<String> {
    ["create", "--description", &format!("neri: before {to}"), "--cleanup-algorithm", "number"].map(String::from).to_vec()
}

/// снимок всей системы перед обновлением, если есть snapper и корень на btrfs; не вышел (нет прав,
/// нет настройки) — обновление идёт дальше без него: снимок страховка, а не условие
fn system_snapshot(to: &str) {
    if neri_px::paths::find_exe("snapper").is_none() {
        return;
    }
    let fs = Command::new("findmnt").args(["-no", "FSTYPE", "/"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if fs != "btrfs" {
        return;
    }
    progress(&crate::tf!("снимок системы (snapper)", "system snapshot (snapper)", "instantâneo do sistema (snapper)"));
    let ok = Command::new("snapper").args(snapshot_args(to)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if !ok {
        progress(&crate::tf!("снимок не вышел (нужны права snapper): ставлю без него", "the snapshot did not work (snapper needs permission): installing without it", "o instantâneo falhou (o snapper precisa de permissão): instalando sem ele"));
    }
}

/// сборка и установка коммита i.target из своего клона; прежние бинари — в откат
pub(crate) fn build_install(i: &Info) -> Result<(), String> {
    require_enabled()?;
    let dir = clone_dir();
    // прошлый переход оборвался посреди checkout: это не правки, а его остатки
    checkout_undo(&dir);
    if !git(&dir, &["status", "--porcelain", "--untracked-files=no"]).unwrap_or_default().is_empty() {
        return Err(crate::tf!("в {} есть правки — убери их, и обновлю", "{} has local edits: remove them and update again", "{} tem alterações locais: remova-as e atualize novamente", dir.display()));
    }
    let from = installed().version;
    system_snapshot(&i.latest);
    progress(&crate::tf!("перехожу на {}", "switching to {}", "trocando para {}", i.reference));
    checkout(&dir, &i.target).map_err(explain)?;
    // прежние бинари и запись об установке — в сторону; точкой отката станут, только если установщик
    // бинари заменил: упавшая сборка не стирает прежнюю точку отката
    let stage = stage_dir();
    crate::config::rm_dir(&stage);
    copy_bins(&bin_dir(), &stage).map_err(|e| e.to_string())?;
    if stamp_path().exists() {
        std::fs::copy(stamp_path(), stage.join("install.json")).map_err(|e| crate::tf!("не удалось сохранить запись об установке для отката: {}", "the install record could not be saved for the way back: {}", "o registro de instalação não pôde ser guardado para a reversão: {}", e))?;
    }
    // старая версия не знает новых настроек и при сохранении их выкинет: снимок, вернутся при обновлении.
    // Не записался снимок — на старую версию не переходим: ключи пропали бы навсегда
    if older(&i.latest, &from) {
        snapshot_settings(&from)?;
    }
    progress(&crate::tf!("сборка и установка (несколько минут)", "build and install (a few minutes)", "compilar e instalar (alguns minutos)"));
    let mut ch = Command::new("bash")
        .arg(dir.join("install.sh"))
        .arg("--update")
        .env("NERI_UPDATE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(out) = ch.stdout.take() {
        use std::io::BufRead;
        for l in std::io::BufReader::new(out).lines().map_while(Result::ok) {
            // шаги установщика («▪ …») — в шелл, остальное — только в лог
            let clean: String = strip_ansi(&l);
            let c = clean.trim();
            if let Some(s) = c.strip_prefix('▪').or_else(|| c.strip_prefix('▸')).or_else(|| c.strip_prefix('✗')) {
                progress(s.trim());
            } else if !c.is_empty() {
                println!("    {c}");
            }
        }
    }
    let ok = ch.wait().map(|s| s.success()).unwrap_or(false);
    keep_stage(&stage);
    // установщик выбранной версии мог не поднять шелл (у старых был такой баг): поднимаем сами
    let up = ensure_shell();
    if must_go_back(ok, up, prev_dir().join("neri-shell").exists()) {
        progress(&crate::tf!("новая версия не запустилась: возвращаю прежнюю", "the new version did not start: going back to the previous one", "a nova versão não iniciou: voltando à anterior"));
        return match rollback_locked() {
            Ok(back) => Err(crate::tf!("{} не запустилась, вернул прежнюю: {}", "{} did not start, went back: {}", "{} não iniciou, voltou: {}", i.latest, back)),
            Err(e) => Err(crate::tf!("{} не запустилась, и вернуться не вышло: {}", "{} did not start and going back failed: {}", "{} não iniciou e a volta falhou: {}", i.latest, e)),
        };
    }
    if !ok {
        return Err(crate::tf!("установка не удалась — подробности в {}", "install failed: details in {}", "falha na instalação: detalhes em {}", log_path().display()));
    }
    if !older(&i.latest, &from) {
        restore_settings(&i.latest);
    }
    Ok(())
}

fn stage_dir() -> PathBuf {
    prev_dir().with_file_name("prev.new")
}

/// бинари в bin_dir уже не те, что отложены перед установкой: отложенные — новая точка отката;
/// те же — установка до них не дошла, прежняя точка отката остаётся
pub(crate) fn keep_stage(stage: &Path) {
    let same = |a: &Path, b: &Path| match (std::fs::read(a), std::fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    };
    let old = stage.join("neri-shell");
    if old.exists() && !same(&old, &bin_dir().join("neri-shell")) {
        crate::config::rm_dir(prev_dir());
        if std::fs::rename(stage, prev_dir()).is_ok() {
            return;
        }
    }
    crate::config::rm_dir(stage);
}

/// a старее b (по номерам версий; пустое — не старее)
pub(crate) fn older(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && ver(a) < ver(b)
}

/// шелл отвечает на сокете; если нет за ~6 с — новый цикл автозапуска niri (второй экземпляр
/// уходит сам). Игру не трогаем: при ней установщик шелл не перезапускал, он жив
pub(crate) fn ensure_shell() -> bool {
    let up = || (0..60).any(|_| crate::ipc::send("ping") || { std::thread::sleep(std::time::Duration::from_millis(100)); false });
    if up() || std::env::var_os("NIRI_SOCKET").is_none() {
        return true;
    }
    let bin = bin_dir().join("neri-shell").to_string_lossy().replace('\'', "'\\''");
    println!("  {}", crate::tf!("шелл не ответил — запускаю его снова", "the shell did not answer: starting it again", "o shell não respondeu: iniciando novamente"));
    let _ = Command::new("niri").args(["msg", "action", "spawn-sh", "--", &format!("until '{bin}'; do sleep 1; done")]).stdin(Stdio::null()).stdout(Stdio::null()).status();
    if !up() {
        println!("  {}", crate::tf!("шелл так и не запустился: neri run в терминале покажет почему", "the shell did not start: neri run in a terminal shows why", "o shell não iniciou: neri run no terminal mostra o motivo"));
        return false;
    }
    true
}

/// X2: установка прошла, а новый шелл не поднялся — вернуть прежнюю версию самому, не оставляя без стола
pub(crate) fn must_go_back(install_ok: bool, shell_up: bool, have_previous: bool) -> bool {
    install_ok && !shell_up && have_previous
}

pub(crate) fn snap_path() -> PathBuf {
    crate::config::state_dir().join("settings-newer.json")
}

/// перед переходом на старую версию: настройки, как есть, с версией, из которой ушли
pub(crate) fn snapshot_settings(from: &str) -> Result<(), String> {
    let Ok(text) = std::fs::read_to_string(crate::config::settings_path()) else { return Ok(()) };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else { return Ok(()) };
    // снимок уже есть (откат через несколько версий) — первый, самый полный, не трогаем
    if snap_path().exists() {
        return Ok(());
    }
    crate::config::write_state(&snap_path(), &(serde_json::json!({ "version": from, "settings": v }).to_string() + "\n"), "the copy of your settings for the older version")
}

/// вернулись на версию не старее снимка: ключи, которых нет в настройках, — из снимка
pub(crate) fn restore_settings(now_ver: &str) {
    let Ok(text) = std::fs::read_to_string(snap_path()) else { return };
    let Ok(snap) = serde_json::from_str::<serde_json::Value>(&text) else {
        crate::config::rm_file(snap_path());
        return;
    };
    if older(now_ver, snap["version"].as_str().unwrap_or("")) {
        return;
    }
    let p = crate::config::settings_path();
    let mut cur = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut added = 0;
    if let Some(old) = snap["settings"].as_object() {
        for (k, v) in old {
            if !cur.contains_key(k) {
                cur.insert(k.clone(), v.clone());
                added += 1;
            }
        }
    }
    if added > 0 && crate::config::write_state(&p, &(serde_json::to_string_pretty(&serde_json::Value::Object(cur)).unwrap_or_default() + "\n"), "the settings kept from the newer version").is_err() {
        // не записались: снимок остаётся, ключи вернутся при следующей попытке
        return;
    }
    crate::config::rm_file(snap_path());
}

/// точки отката установщика (installer/backup.sh), новые первыми: папка и версия
pub fn snapshots() -> Vec<(PathBuf, String)> {
    let root = crate::config::state_dir().join("snapshots");
    let mut v: Vec<PathBuf> = std::fs::read_dir(root).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.join("paths").is_file()).collect()).unwrap_or_default();
    v.sort();
    v.reverse();
    v.into_iter().map(|d| {
        let ver = std::fs::read_to_string(d.join("version")).map(|s| s.trim().to_string()).unwrap_or_default();
        (d, if ver.is_empty() { "?".to_string() } else { ver })
    }).collect()
}

/// вернуть из точки отката то, что сгенерировано (G): бинари и конфиги; своё (U) — настройки, раскладка
/// экранов, user.kdl — человек мог поменять после обновления, их не трогаем. Файла, которого в точке
/// не было (модуль поставлен обновлением), быть не должно. Ссылка возвращается ссылкой (установщик
/// копирует их как есть, `cp -a`); один неудачный файл не останавливает остальные — ошибка в конце
fn snapshot_back(d: &Path) -> std::io::Result<()> {
    let list = std::fs::read_to_string(d.join("paths"))?;
    let mut res = Ok(());
    for line in list.lines() {
        let Some(("G", p)) = line.split_once(' ') else { continue };
        let target = Path::new(p);
        let src = d.join(format!("files{p}"));
        let one = || -> std::io::Result<()> {
            let Ok(m) = std::fs::symlink_metadata(&src) else {
                return if std::fs::symlink_metadata(target).is_ok() { std::fs::remove_file(target) } else { Ok(()) };
            };
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = PathBuf::from(format!("{p}.neri-new"));
            crate::config::rm_file(&tmp);
            if m.file_type().is_symlink() {
                std::os::unix::fs::symlink(std::fs::read_link(&src)?, &tmp)?;
            } else {
                std::fs::copy(&src, &tmp)?;
            }
            std::fs::rename(&tmp, target)
        };
        if let Err(e) = one() {
            if res.is_ok() {
                res = Err(e);
            }
        }
    }
    res
}

/// откат возможен: есть точка отката или прошлые бинари
pub fn can_rollback() -> bool {
    !snapshots().is_empty() || prev_dir().join("neri-shell").exists()
}

/// версия прошлой сборки (для мгновенного отката), если она есть
pub fn prev_version() -> Option<String> {
    if let Some((_, v)) = snapshots().first() {
        return Some(v.clone());
    }
    if !prev_dir().join("neri-shell").exists() {
        return None;
    }
    let s: Stamp = std::fs::read_to_string(prev_dir().join("install.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    Some(if s.version.is_empty() { "?".into() } else { s.version })
}

pub(crate) fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut esc = false;
    for c in s.chars() {
        match c {
            '\x1b' => esc = true,
            c if esc && c.is_ascii_alphabetic() => esc = false,
            _ if esc => {}
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

/// вернуть бинари, что стояли до последнего обновления
pub fn rollback() -> Result<String, String> {
    require_enabled()?;
    let Some(_l) = lock() else { return Err(crate::tf!("обновление уже идёт", "an update is already running", "uma atualização já está em andamento")) };
    rollback_locked()
}

/// версия, на которую вернётся откат, старше переименования Nemo → Neri (3.4.0), а стоит уже Neri: бинари вернуть можно,
/// а папки настроек уже переехали — Neri сам назад не вернётся, нужна копия (neri-rescue-… или прежний выпуск)
pub(crate) fn crosses_rename(to: &str, from: &str) -> bool {
    older(to, "3.4.0") && !older(from, "3.4.0")
}

fn rollback_locked() -> Result<String, String> {
    if let Some(to) = snapshots().into_iter().next().map(|(_, v)| v).or_else(prev_version) {
        if crosses_rename(&to, &installed().version) {
            return Err(crate::tf!("назад до {} Neri сам не вернёт: настройки уже переехали в папки Neri. Поставьте {} заново из выпуска и верните настройки из копии (neri-rescue-… в домашней папке, если она есть)", "Neri cannot go back to {} by itself: the settings have moved to Neri's folders. Install {} again from its release and put the settings back from the copy (neri-rescue-… in the home folder, if there is one)", "o Neri não volta sozinho para {}: as configurações já estão nas pastas do Neri. Instale {} de novo e restaure as configurações da cópia (neri-rescue-… na pasta pessoal, se houver)", to, to));
        }
    }
    // бинари станут старыми: следующий запуск установщика не должен считать, что этот исходник уже стоит
    crate::config::rm_dir(crate::config::state_dir().join("built"));
    if let Some((d, ver)) = snapshots().into_iter().next() {
        let from = installed().version;
        if older(&ver, &from) {
            snapshot_settings(&from)?;
        }
        if let Err(e) = snapshot_back(&d) {
            // вернулось всё, что смогло (бинари в их числе): шелл — на них; точка отката остаётся для повтора
            restart_shell();
            return Err(e.to_string());
        }
        if older(&ver, "3.0.0") {
            crate::dirs::back_to_old();
        }
        crate::config::rm_dir(&d);
        crate::config::rm_dir(prev_dir());
        if !older(&ver, &from) {
            restore_settings(&ver);
        }
        restart_shell();
        return Ok(crate::tf!("вернул {}", "rolled back to {}", "revertido para {}", installed().version));
    }
    let p = prev_dir();
    if !p.join("neri-shell").exists() {
        return Err(crate::tf!("откатывать не на что: прежней сборки нет", "nothing to roll back to: no previous build", "não há como reverter: sem compilação anterior"));
    }
    let from = installed().version;
    let to = prev_version().unwrap_or_default();
    if older(&to, &from) {
        snapshot_settings(&from)?;
    }
    copy_bins(&p, &bin_dir()).map_err(|e| e.to_string())?;
    if older(&to, "3.0.0") {
        crate::dirs::back_to_old();
    }
    if p.join("install.json").exists() {
        std::fs::copy(p.join("install.json"), stamp_path()).map_err(|e| crate::tf!("не удалось вернуть запись об установке: {}", "the install record could not be put back: {}", "o registro de instalação não pôde ser restaurado: {}", e))?;
    }
    crate::config::rm_dir(&p);
    if !older(&to, &from) {
        restore_settings(&to);
    }
    restart_shell();
    Ok(crate::tf!("вернул {}", "rolled back to {}", "revertido para {}", installed().version))
}

/// перезапуск шелла, если он работает и игра не в фокусе
/// перезапустить шелл новым бинарём и дождаться именно нового: сокет создаётся заново (другой
/// inode) и отвечает. Не дождались за ~8 с — ensure_shell. При игре не трогаем
pub fn restart_shell() {
    if crate::niri::game_focused() {
        println!("{}", crate::tf!("  игра в фокусе — шелл перезапустится сам при следующем входе (или: neri restart)", "  a game has focus: the shell restarts at the next login (or: neri restart)", "  um jogo está em foco: o shell reinicia no próximo login (ou: neri restart)"));
        return;
    }
    use std::os::unix::fs::MetadataExt;
    let ino = || std::fs::metadata(crate::ipc::path()).map(|m| m.ino()).ok();
    let before = ino();
    if !crate::ipc::send("restart") {
        ensure_shell();
        return;
    }
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if ino() != before && crate::ipc::send("ping") {
            return;
        }
    }
    ensure_shell();
}

/// записать, что установлено (из дерева dir): установщик и tools/deploy.sh
pub fn stamp(dir: &Path, components: &str) -> Result<(), String> {
    let version = std::fs::read_to_string(dir.join("VERSION")).map(|v| v.trim().to_string()).unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
    let commit = git(dir, &["rev-parse", "HEAD"]).unwrap_or_default();
    let dirty = !git(dir, &["status", "--porcelain", "--untracked-files=no"]).unwrap_or_default().is_empty();
    let mut repo = git(dir, &["remote", "get-url", "origin"]).unwrap_or_default();
    // свой клон обновлений: адрес тот же, что у исходной установки
    if repo.is_empty() || repo.starts_with('/') {
        repo = installed().repo;
    }
    let old = installed();
    let components = if components.is_empty() { old.components } else { components.to_string() };
    save_json(&stamp_path(), &Stamp { version, commit, dirty, repo, components, date: now() });
    Ok(())
}

#[cfg(test)]
mod snapshot_tests {
    #[test]
    fn the_snapshot_names_the_version_and_cleans_itself_up() {
        let a = super::snapshot_args("3.2.0");
        assert_eq!(a[0], "create");
        assert!(a.iter().any(|x| x == "neri: before 3.2.0"));
        assert!(a.windows(2).any(|w| w == ["--cleanup-algorithm", "number"]));
    }
}

#[cfg(test)]
mod override_tests {
    use super::*;

    #[test]
    fn an_override_leaves_one_complete_line_in_the_log() {
        let i = Info { latest: "9.9.9".into(), target: "abc123".into(), sig: "bad".into(), ..Default::default() };
        let l = override_line(1_700_000_000, &i, "require", "apply --force");
        assert_eq!(l, "1700000000\tversion=9.9.9\tcommit=abc123\tsignature=bad\tpolicy=require\tdecided=apply --force\n");
        assert_eq!(l.matches('\n').count(), 1, "one line per decision");
    }
}

#[cfg(test)]
mod goback_tests {
    #[test]
    fn a_new_version_that_does_not_start_goes_back_only_when_there_is_something_to_go_back_to() {
        assert!(super::must_go_back(true, false, true));
        assert!(!super::must_go_back(true, true, true), "the shell is up: stay");
        assert!(!super::must_go_back(false, false, true), "the install itself failed: the old one is still there");
        assert!(!super::must_go_back(true, false, false), "no previous build kept");
    }

    #[test]
    fn going_back_across_the_rename_is_refused() {
        assert!(super::crosses_rename("3.3.1", "3.4.2"));
        assert!(!super::crosses_rename("3.4.1", "3.4.2"));
        assert!(!super::crosses_rename("3.3.0", "3.3.1"));
    }
}

#[cfg(test)]
mod copy_tests {
    use super::{copy_bins, BINS};

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("neri-upinstall-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: the folder may not exist yet
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_rollback_puts_back_every_program_the_installer_installs() {
        let (prev, bin) = (tmp("prev"), tmp("bin"));
        for b in BINS {
            std::fs::write(prev.join(b), format!("old {b}")).unwrap();
            std::fs::write(bin.join(b), format!("new {b}")).unwrap();
        }
        copy_bins(&prev, &bin).unwrap();
        for b in BINS {
            assert_eq!(std::fs::read_to_string(bin.join(b)).unwrap(), format!("old {b}"), "{b} is back at the previous version");
        }
        let left: Vec<_> = std::fs::read_dir(&bin).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".new")).collect();
        assert!(left.is_empty(), "no temporary files stay behind");
        for b in ["neri-monitor", "neri-game", "neri-updates"] {
            assert!(BINS.contains(&b), "{b} belongs to the rollback point");
        }
    }

    #[test]
    fn a_failed_copy_changes_nothing_in_the_install() {
        let (prev, bin) = (tmp("prev2"), tmp("bin2"));
        std::fs::write(bin.join("neri-shell"), "new shell").unwrap();
        std::fs::write(bin.join("neri-files"), "new files").unwrap();
        std::fs::write(prev.join("neri-shell"), "old shell").unwrap();
        // the second program cannot be read: a directory where the file should be
        std::fs::create_dir(prev.join("neri-files")).unwrap();
        assert!(copy_bins(&prev, &bin).is_err());
        assert_eq!(std::fs::read_to_string(bin.join("neri-shell")).unwrap(), "new shell", "the shell was not swapped half way");
        assert_eq!(std::fs::read_to_string(bin.join("neri-files")).unwrap(), "new files");
        assert!(!bin.join(".neri-shell.new").exists(), "the staged copy is removed");
    }

    #[test]
    fn programs_missing_in_the_rollback_point_are_left_alone() {
        let (prev, bin) = (tmp("prev3"), tmp("bin3"));
        std::fs::write(prev.join("neri-shell"), "old").unwrap();
        std::fs::write(bin.join("neri-calc"), "kept").unwrap();
        copy_bins(&prev, &bin).unwrap();
        assert_eq!(std::fs::read_to_string(bin.join("neri-calc")).unwrap(), "kept");
    }
}
