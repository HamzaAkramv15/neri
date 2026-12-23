// The clipboard watchers (CB-8). Before, niri started two `wl-paste --watch` lines at login and nobody looked again:
// if the text one died (or never started) the history silently stopped. Now the shell owns them: it checks a few seconds
// after its own start and then every minute, starts what is missing, and `neri doctor` can say what runs.
// Nothing is logged about what was copied. A password manager's copy (x-kde-passwordManagerHint) is never stored.
// Capture can be paused (file `clip-paused` in the state folder); a paused history starts no watcher.

use neri_px::paths::pids;

/// the stored-text watcher command (the same text `tools/test-clip.sh` runs with stand-ins)
pub const TEXT_STORE: &str = "wl-paste --list-types | grep -qx x-kde-passwordManagerHint && exit 0; exec cliphist store";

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

fn start(w: Watch) {
    let line = match w {
        Watch::Text => format!("wl-paste --type text --watch sh -c '{TEXT_STORE}'"),
        Watch::Image => "wl-paste --type image --watch cliphist store".to_string(),
    };
    // own session: the watcher must outlive nothing but the login, and must not die with the shell
    let _ = std::process::Command::new("setsid").args(["-f", "sh", "-c", &format!("exec {line}")]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map(|mut c| c.wait());
}

/// start the missing watchers; returns how many were started. Needs wl-paste and cliphist; without them nothing happens
pub fn ensure() -> usize {
    if paused() || !crate::doctor::which("wl-paste") || !crate::doctor::which("cliphist") {
        return 0;
    }
    let up = running();
    let mut n = 0;
    for w in [Watch::Text, Watch::Image] {
        if !up.contains(&w) {
            start(w);
            n += 1;
        }
    }
    n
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

/// `neri clip status|pause|resume`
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
    fn the_text_command_skips_password_managers() {
        assert!(TEXT_STORE.contains("x-kde-passwordManagerHint"));
        assert!(TEXT_STORE.ends_with("exec cliphist store"));
    }
}
