// A blocking exclusive lock on a side file, for the places where two neri processes (the shell and a `neri` command) could write the same
// thing at once: the journal ids, the journal trim, the niri config write with its put-back. The lock goes when the guard is dropped.

use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

pub struct Guard(std::fs::File);

impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: unlock on a descriptor this guard still owns; it touches no memory (closing would release it anyway)
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

/// the side file for `path`: the same name with `.lock` added
pub fn lock_path(path: &Path) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(".lock");
    PathBuf::from(s)
}

/// wait for the exclusive lock on `path`'s side file; None when the lock file cannot be opened (the caller goes on unlocked and says so)
pub fn exclusive(path: &Path) -> Option<Guard> {
    use std::os::unix::fs::OpenOptionsExt;
    let lp = lock_path(path);
    if let Some(d) = lp.parent() {
        crate::config::mkdirs(d.to_path_buf());
    }
    let f = match std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).open(&lp) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("neri: no lock file {}: {e}", lp.display());
            return None;
        }
    };
    // SAFETY: flock on a file descriptor that `f` owns and keeps open for the call; it touches no memory.
    let ok = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) } == 0;
    ok.then_some(Guard(f))
}
