// The game that runs now, for the shell: one line in the runtime folder while neri-game keeps a game going, so the shell knows which per-game
// choices to apply (notifications, keyboard light style) without guessing from a window's name. The line is `pid TAB id TAB dnd TAB kbd`
// (dnd and kbd empty when the game follows the global setting). It is removed when the game ends; a line whose pid is dead is ignored.
// A Steam game started through its steam:// URL has no neri-game process around it while it runs, so it has no line: its choices do not apply.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Now {
    pub pid: u32,
    pub id: String,
    pub dnd: String,
    pub kbd: String,
}

pub fn file(runtime: &Path) -> PathBuf {
    runtime.join("neri-game-now")
}

impl Now {
    pub fn line(&self) -> String {
        format!("{}\t{}\t{}\t{}\n", self.pid, self.id, self.dnd, self.kbd)
    }
    pub fn parse(text: &str) -> Option<Now> {
        let mut f = text.lines().next()?.split('\t');
        let pid = f.next()?.parse().ok()?;
        let id = f.next()?.to_string();
        let (dnd, kbd) = (f.next().unwrap_or("").to_string(), f.next().unwrap_or("").to_string());
        (!id.is_empty()).then_some(Now { pid, id, dnd, kbd })
    }
}

pub fn write(runtime: &Path, n: &Now) {
    let tmp = runtime.join(".neri-game-now.tmp");
    if std::fs::write(&tmp, n.line()).is_ok() {
        let _ = std::fs::rename(&tmp, file(runtime)); // ignore-ok: no runtime folder: the choices simply do not apply
    }
}

/// take the line away, but only when it is ours (two games can run at once; the later one owns the line)
pub fn clear(runtime: &Path, pid: u32) {
    let ours = std::fs::read_to_string(file(runtime)).ok().and_then(|t| Now::parse(&t)).is_some_and(|n| n.pid == pid);
    if ours {
        let _ = std::fs::remove_file(file(runtime)); // ignore-ok: already gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_round_trips_and_junk_is_nothing() {
        let n = Now { pid: 42, id: "tidebreak".into(), dnd: "on".into(), kbd: String::new() };
        assert_eq!(Now::parse(&n.line()), Some(n.clone()));
        assert_eq!(Now::parse("42\ttidebreak\n").unwrap().dnd, "");
        assert_eq!(Now::parse("x\ty"), None);
        assert_eq!(Now::parse("42\t\t\t"), None);
        assert_eq!(Now::parse(""), None);
    }

    #[test]
    fn only_the_owner_clears_the_line() {
        let d = std::env::temp_dir().join(format!("neri-now-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
        std::fs::create_dir_all(&d).unwrap();
        write(&d, &Now { pid: 7, id: "a".into(), ..Now::default() });
        clear(&d, 8);
        assert!(file(&d).exists(), "another pid does not clear it");
        clear(&d, 7);
        assert!(!file(&d).exists());
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
    }
}
