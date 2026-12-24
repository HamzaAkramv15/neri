// The clipboard watchers (CB-8). Before, niri started two `wl-paste --watch` lines at login and nobody looked again:
// if the text one died (or never started) the history silently stopped. Now the shell owns them: it checks a few seconds
// after its own start and then every minute, starts what is missing, and `neri doctor` can say what runs.
// Nothing is logged about what was copied. A password manager's copy (x-kde-passwordManagerHint) is never stored.
// Capture can be paused (file `clip-paused` in the state folder); a paused history starts no watcher.

use neri_px::paths::pids;

/// the password-manager guard (the same text `tools/test-clip.sh` runs with stand-ins)
pub const GUARD: &str = "wl-paste --list-types | grep -qx x-kde-passwordManagerHint && exit 0";

/// the stored-text watcher command: guard (unless switched off), store with the size limit, then note the time and the source app
pub fn text_store(set: &crate::config::Settings) -> String {
    let guard = if set.clip_skip_passwords { format!("{GUARD}; ") } else { String::new() };
    format!("{guard}{}", store_note(set))
}

fn store_note(set: &crate::config::Settings) -> String {
    let me = neri_px::paths::self_exe();
    format!("cliphist -max-items {} store && '{}' clip note", set.clip_max_items, me.to_string_lossy().replace('\'', ""))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Watch {
    Text,
    Image,
}

fn paused_file() -> std::path::PathBuf {
    crate::config::state_dir().join("clip-paused")
}

pub fn paused() -> bool {
    paused_file().exists()
}

/// the `--type` of a running `wl-paste --watch`, from its command line
fn watch_type(pid: u32) -> Option<Watch> {
    let c = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let parts: Vec<&[u8]> = c.split(|b| *b == 0).collect();
    let i = parts.iter().position(|p| *p == b"--type")?;
    match parts.get(i + 1)? {
        p if *p == b"text" => Some(Watch::Text),
        p if *p == b"image" => Some(Watch::Image),
        _ => None,
    }
}

/// which watchers are running now
pub fn running() -> Vec<Watch> {
    pids("wl-paste", "--watch").into_iter().filter_map(watch_type).collect()
}

/// the shell line that runs one watcher
fn watch_line(w: Watch, set: &crate::config::Settings) -> String {
    let cmd = match w {
        Watch::Text => text_store(set),
        Watch::Image => format!("'{}' clip image", neri_px::paths::self_exe().to_string_lossy().replace('\'', "")),
    };
    let ty = if w == Watch::Text { "text" } else { "image" };
    format!("exec wl-paste --type {ty} --watch sh -c \"{}\"", cmd.replace('"', "\\\""))
}

fn start(w: Watch, set: &crate::config::Settings) {
    let line = watch_line(w, set);
    // own session: the watcher must not die with the shell
    let _ = std::process::Command::new("setsid").args(["-f", "sh", "-c", &line]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|mut c| c.wait());
}

/// start the missing watchers; returns how many were started. Needs wl-paste and cliphist; without them nothing happens
pub fn ensure() -> usize {
    if paused() || !crate::doctor::which("wl-paste") || !crate::doctor::which("cliphist") {
        return 0;
    }
    let set = crate::config::Settings::load();
    prune(set.clip_auto_clear_days);
    let up = running();
    let mut n = 0;
    for w in [Watch::Text, Watch::Image] {
        if !up.contains(&w) {
            start(w, &set);
            n += 1;
        }
    }
    n
}

// ── what the history knows about each entry: when, and from which app (never the content) ──

fn meta_path() -> std::path::PathBuf {
    crate::clipui::clip_dir().join("meta.tsv")
}

/// `id<TAB>unix seconds<TAB>app-id` lines; a later line for the same id wins
pub fn parse_meta(text: &str) -> std::collections::HashMap<String, (i64, String)> {
    let mut m = std::collections::HashMap::new();
    for l in text.lines() {
        let mut p = l.split('\t');
        let (Some(id), Some(ts)) = (p.next(), p.next().and_then(|t| t.parse::<i64>().ok())) else { continue };
        m.insert(id.to_string(), (ts, p.next().unwrap_or("").to_string()));
    }
    m
}

pub fn read_meta() -> std::collections::HashMap<String, (i64, String)> {
    parse_meta(&std::fs::read_to_string(meta_path()).unwrap_or_default())
}

/// the app-id list of the setting contains this app (whole ids, any case)
pub fn is_excluded(app: &str, list: &str) -> bool {
    !app.is_empty() && list.split(',').map(str::trim).any(|e| !e.is_empty() && e.eq_ignore_ascii_case(app))
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn cliphist_ids() -> Vec<String> {
    let o = std::process::Command::new("cliphist").arg("list").output().map(|o| o.stdout).unwrap_or_default();
    String::from_utf8_lossy(&o).lines().filter_map(|l| l.split('\t').next()).map(String::from).collect()
}

fn delete_ids(ids: &[String]) {
    use std::io::Write;
    let Ok(mut c) = std::process::Command::new("cliphist").arg("delete").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn() else { return };
    if let Some(mut i) = c.stdin.take() {
        for id in ids {
            let _ = writeln!(i, "{id}\t");
        }
    }
    let _ = c.wait();
}

fn focused_app() -> String {
    let o = std::process::Command::new("niri").args(["msg", "-j", "focused-window"]).stderr(std::process::Stdio::null()).output().map(|o| o.stdout).unwrap_or_default();
    serde_json::from_slice::<serde_json::Value>(&o).ok().and_then(|v| v["app_id"].as_str().map(String::from)).unwrap_or_default()
}

/// called by the watcher right after `cliphist store`: remember the time and the focused app of the newest entry, or drop it when that
/// app is on the exclude list. Nothing about the content is read or logged.
pub fn note() {
    let Some(id) = cliphist_ids().into_iter().next() else { return };
    let set = crate::config::Settings::load();
    let app = focused_app();
    if is_excluded(&app, &set.clip_exclude) {
        delete_ids(&[id]);
        return;
    }
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let _ = crate::clipui::clip_dir_private();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(meta_path()) {
        let _ = writeln!(f, "{id}\t{}\t{}", now(), app.replace(['\t', '\n'], " "));
    }
}

/// cliphist silently drops anything over 5 MB, and a screenshot of a big screen is often more: those images are kept here instead
pub const CLIPHIST_MAX: usize = 4_900_000;
/// how many big images are kept (the oldest go first); they are not pins
pub const BIG_KEEP: usize = 5;
/// the biggest image taken in at all
const BIG_CAP: u64 = 96 << 20;

/// `neri clip image`: the image watcher pipes the clipboard picture here. Small: to cliphist as before. Big: saved as our own entry
/// (folder 0700, files 0600, the newest BIG_KEEP kept). The same exclude list as for text applies.
fn image_store() -> i32 {
    use std::io::Read;
    let mut data = vec![];
    if std::io::stdin().take(BIG_CAP + 1).read_to_end(&mut data).is_err() || data.is_empty() {
        return 0;
    }
    let set = crate::config::Settings::load();
    if data.len() <= CLIPHIST_MAX {
        let ok = std::process::Command::new("cliphist")
            .args(["-max-items", &set.clip_max_items.to_string(), "store"])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .ok()
            .and_then(|mut ch| {
                use std::io::Write;
                ch.stdin.take()?.write_all(&data).ok()?;
                ch.wait().ok()
            })
            .is_some_and(|s| s.success());
        if ok {
            note();
        } else {
            eprintln!("{}", crate::tf!("neri clip: cliphist не принял картинку", "neri clip: cliphist did not take the image", "neri clip: o cliphist não aceitou a imagem"));
        }
        return 0;
    }
    if data.len() as u64 > BIG_CAP {
        eprintln!("{}", crate::tf!("neri clip: картинка больше 96 МБ, в историю не попала", "neri clip: the image is over 96 MB and is not kept in the history", "neri clip: a imagem tem mais de 96 MB e não entra no histórico"));
        return 0;
    }
    if is_excluded(&focused_app(), &set.clip_exclude) {
        return 0;
    }
    crate::clipui::keep_big_image(&data);
    0
}

/// erase entries older than `days` (0 = never) and forget the notes of entries that are gone; pins are copies and stay
pub fn prune(days: i32) {
    let meta = read_meta();
    if meta.is_empty() {
        return;
    }
    let live: std::collections::HashSet<String> = cliphist_ids().into_iter().collect();
    let cut = now() - days as i64 * 86400;
    if days > 0 {
        let old: Vec<String> = meta.iter().filter(|(id, (ts, _))| *ts < cut && live.contains(*id)).map(|(id, _)| id.clone()).collect();
        delete_ids(&old);
    }
    // rewrite the notes only when they hold dead ids, so a quiet minute writes nothing
    if meta.keys().any(|id| !live.contains(id)) || days > 0 {
        let keep: Vec<(&String, &(i64, String))> = meta.iter().filter(|(id, (ts, _))| live.contains(*id) && (days == 0 || *ts >= cut)).collect();
        let mut t = String::new();
        for (id, (ts, app)) in keep {
            t.push_str(&format!("{id}\t{ts}\t{app}\n"));
        }
        crate::config::put_bytes(meta_path(), t, "the clipboard notes");
        crate::config::chmod(meta_path(), 0o600);
    }
}

/// stop the watchers (pause): only the ones started for the history
pub fn stop() {
    for pid in pids("wl-paste", "--watch") {
        if watch_type(pid).is_some() {
            // SAFETY: kill with a pid we just read from /proc, SIGTERM; a stale pid at worst fails.
            unsafe { libc::kill(pid as i32, libc::SIGTERM) };
        }
    }
}

/// pause or resume capture; pausing also stops the watchers, resuming starts them
pub fn set_paused(on: bool) {
    if on {
        crate::config::put_bytes(paused_file(), "", "the clipboard pause mark");
        stop();
    } else {
        crate::config::rm_file(paused_file());
        ensure();
    }
}

fn exclude_cli(a: &[&str]) -> i32 {
    let set = crate::config::Settings::load();
    let mut list: Vec<String> = set.clip_exclude.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    match (a.first().copied(), a.get(1)) {
        (Some("add"), Some(app)) => {
            if !list.iter().any(|e| e.eq_ignore_ascii_case(app)) {
                list.push(app.to_string());
            }
        }
        (Some("remove"), Some(app)) => list.retain(|e| !e.eq_ignore_ascii_case(app)),
        (None, _) | (Some("list"), _) => {
            for e in &list {
                println!("{e}");
            }
            return 0;
        }
        _ => {
            eprintln!("neri clip exclude [add|remove APP-ID | list]");
            return 2;
        }
    }
    crate::cli::config(&["set".to_string(), "clipExclude".to_string(), list.join(",")])
}

/// `neri clip status|pause|resume|exclude`
pub fn cli(a: &[&str]) -> i32 {
    match a.first().copied() {
        Some("pause") => {
            set_paused(true);
            println!("{}", crate::tf!("История буфера на паузе: новое не записывается.", "Clipboard history paused: nothing new is recorded.", "Histórico da área de transferência em pausa: nada novo é gravado."));
            0
        }
        Some("resume") => {
            set_paused(false);
            println!("{}", crate::tf!("История буфера снова записывается.", "Clipboard history is recording again.", "O histórico da área de transferência voltou a gravar."));
            0
        }
        Some("note") => {
            note();
            0
        }
        Some("image") => image_store(),
        Some("exclude") => exclude_cli(&a[1..]),
        None | Some("status") => {
            let up = running();
            let word = |w: Watch, name: String| format!("{name}: {}", if up.contains(&w) { crate::tf!("работает", "running", "ativo") } else { crate::tf!("не работает", "not running", "parado") });
            if paused() {
                println!("{}", crate::tf!("на паузе", "paused", "em pausa"));
            }
            println!("{}", word(Watch::Text, crate::tf!("текст", "text", "texto")));
            println!("{}", word(Watch::Image, crate::tf!("картинки", "images", "imagens")));
            0
        }
        _ => {
            eprintln!("neri clip [status|pause|resume]");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_command_skips_password_managers_unless_switched_off() {
        let mut s = crate::config::Settings::default();
        let on = text_store(&s);
        assert!(on.starts_with(GUARD) && on.contains("cliphist -max-items 500 store") && on.ends_with("clip note"));
        s.clip_skip_passwords = false;
        assert!(!text_store(&s).contains("x-kde-passwordManagerHint"));
    }

    #[test]
    fn the_watcher_line_reaches_wl_paste_as_one_command() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("neri-clipwatch-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let stub = d.join("wl-paste");
        std::fs::write(&stub, "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done\n").unwrap();
        std::fs::set_permissions(&stub, std::fs::Permissions::from_mode(0o755)).unwrap();
        let set = crate::config::Settings::default();
        let out = std::process::Command::new("sh").args(["-c", &watch_line(Watch::Text, &set)]).env("PATH", format!("{}:/usr/bin:/bin", d.display())).output().unwrap();
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: a test folder in the temp dir
        let lines: Vec<String> = String::from_utf8_lossy(&out.stdout).lines().map(String::from).collect();
        assert_eq!(&lines[..5], ["--type", "text", "--watch", "sh", "-c"], "{lines:?}");
        assert_eq!(lines.len(), 6, "the store command is ONE argument: {lines:?}");
        assert_eq!(lines[5], text_store(&set));
    }

    #[test]
    fn meta_lines_round_trip_and_the_newest_wins() {
        let m = parse_meta("5\t100\tkitty\n6\t200\t\n5\t300\tfirefox\nbroken\n");
        assert_eq!(m.get("5"), Some(&(300, "firefox".to_string())));
        assert_eq!(m.get("6"), Some(&(200, String::new())));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn excluded_apps_match_by_whole_id_ignoring_case() {
        assert!(is_excluded("org.keepassxc.KeePassXC", "firefox, org.keepassxc.keepassxc"));
        assert!(!is_excluded("kitty", "kitty2"));
        assert!(!is_excluded("", "kitty"));
    }
}
