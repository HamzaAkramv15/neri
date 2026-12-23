// The journal of changes a person could regret (ADR 0012): one append-only file, `~/.local/state/neri/journal.jsonl`, mode 0600, local only.
// Every change is a transaction: a Begin line (who, when, what in plain words, how reversible, what is needed to undo it), then a Commit line.
// A Begin with no Commit after a crash is closed at the next start (Abort), and the providers that wrote it can roll it back. The existing ways
// back (settings undo, notifications, display revert, niri config copy, updater snapshots) become providers of this journal one by one; this
// first slice is the journal itself, the start-up recovery and the history, and it already carries the power actions.
// i18n: tf!

use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
#[cfg(test)]
use std::path::Path;

/// at most this many entries, and none older than this, are kept
pub const KEEP_ENTRIES: usize = 500;
pub const KEEP_SECS: u64 = 30 * 24 * 3600;

/// how reversible a change is: said to the person before they act when it is `Never`
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// an exact undo exists
    Reversible,
    /// undo restores most of it and says what it does not
    Partly,
    /// cannot be undone
    Never,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Line {
    Begin { id: u64, at: u64, actor: String, what: String, class: Class, undo: serde_json::Value },
    Commit { id: u64, at: u64 },
    Abort { id: u64, at: u64, why: String },
    /// the change was undone (by `neri undo`, Super+Z or the Changes sheet): it is not offered again
    Undone { id: u64, at: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// begun and not finished (a crash, or still running)
    Pending,
    Done,
    Aborted,
    /// it was done and then undone
    Undone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: u64,
    pub at: u64,
    pub actor: String,
    pub what: String,
    pub class: Class,
    pub undo: serde_json::Value,
    pub state: State,
}

pub struct Journal {
    path: PathBuf,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// the journal of this person
pub fn default() -> Journal {
    Journal::new(crate::config::state_dir().join("journal.jsonl"))
}

impl Journal {
    pub fn new(path: PathBuf) -> Journal {
        Journal { path }
    }

    #[cfg(test)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// one writer at a time over the whole journal, across processes (the shell and a `neri` command)
    fn lock(&self) -> Option<crate::flock::Guard> {
        crate::flock::exclusive(&self.path)
    }

    fn append(&self, line: &Line) -> std::io::Result<()> {
        let _g = self.lock();
        self.append_locked(line)
    }

    fn append_locked(&self, line: &Line) -> std::io::Result<()> {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(&self.path)?;
        let mut s = serde_json::to_string(line).unwrap_or_default();
        // a line cut off by a crash must not swallow the next one: a new line always starts on a fresh row
        if std::fs::read(&self.path).map(|b| !b.is_empty() && b.last() != Some(&b'\n')).unwrap_or(false) {
            s.insert(0, '\n');
        }
        s.push('\n');
        f.write_all(s.as_bytes())?;
        // a line that is acknowledged is on disk: a crash right after cannot lose the record of what was about to happen
        f.sync_data()
    }

    /// start a transaction; the number is what `commit` and `abort` need
    pub fn begin(&self, actor: &str, what: &str, class: Class, undo: serde_json::Value) -> std::io::Result<u64> {
        // the number is taken and written under one lock: two processes cannot be given the same one
        let _g = self.lock();
        let id = self.entries().iter().map(|e| e.id).max().unwrap_or(0) + 1;
        self.append_locked(&Line::Begin { id, at: now(), actor: actor.into(), what: what.into(), class, undo })?;
        Ok(id)
    }

    pub fn commit(&self, id: u64) -> std::io::Result<()> {
        self.append(&Line::Commit { id, at: now() })
    }

    pub fn abort(&self, id: u64, why: &str) -> std::io::Result<()> {
        self.append(&Line::Abort { id, at: now(), why: why.into() })
    }

    pub fn mark_undone(&self, id: u64) -> std::io::Result<()> {
        self.append(&Line::Undone { id, at: now() })
    }

    pub fn get(&self, id: u64) -> Option<Entry> {
        self.entries().into_iter().rev().find(|e| e.id == id)
    }

    /// the newest change that can be undone now: done, not already undone, not a "never"
    pub fn newest_undoable(&self) -> Option<Entry> {
        self.entries().into_iter().rev().find(|e| e.state == State::Done && e.class != Class::Never && e.undo.get("kind").is_some())
    }

    /// a change that is done in one step (the thing happens right after this call): begin and commit together
    pub fn record(&self, actor: &str, what: &str, class: Class, undo: serde_json::Value) -> std::io::Result<u64> {
        let id = self.begin(actor, what, class, undo)?;
        self.commit(id)?;
        Ok(id)
    }

    /// everything in the file, oldest first; a line that cannot be read (a write cut off by a crash) is skipped, never fatal
    pub fn entries(&self) -> Vec<Entry> {
        let Ok(text) = std::fs::read_to_string(&self.path) else { return vec![] };
        let mut v: Vec<Entry> = vec![];
        for l in text.lines() {
            let Ok(line) = serde_json::from_str::<Line>(l) else { continue };
            match line {
                Line::Begin { id, at, actor, what, class, undo } => v.push(Entry { id, at, actor, what, class, undo, state: State::Pending }),
                Line::Commit { id, .. } => {
                    if let Some(e) = v.iter_mut().rev().find(|e| e.id == id) {
                        e.state = State::Done;
                    }
                }
                Line::Abort { id, .. } => {
                    if let Some(e) = v.iter_mut().rev().find(|e| e.id == id) {
                        e.state = State::Aborted;
                    }
                }
                Line::Undone { id, .. } => {
                    if let Some(e) = v.iter_mut().rev().find(|e| e.id == id) {
                        e.state = State::Undone;
                    }
                }
            }
        }
        v
    }

    /// at start: close every transaction that was begun and never finished (the process died in the middle), and return them, so the providers
    /// that wrote them can put their things back; nothing is left half done on the books
    pub fn recover(&self) -> Vec<Entry> {
        let pending: Vec<Entry> = self.entries().into_iter().filter(|e| e.state == State::Pending).collect();
        for e in &pending {
            if let Err(err) = self.abort(e.id, "the program ended before the change was finished") {
                eprintln!("neri: could not close the journal entry {}: {err}", e.id);
            }
        }
        pending
    }

    /// keep the newest `max_entries` and nothing older than `max_age` seconds before `now`; the file is rewritten whole and atomically
    pub fn prune(&self, max_entries: usize, max_age: u64, now: u64) -> usize {
        // read and rewrite under the lock: a line another process appends in between is not lost
        let _g = self.lock();
        let all = self.entries();
        let keep: Vec<&Entry> = all.iter().filter(|e| now.saturating_sub(e.at) <= max_age).collect();
        let keep: Vec<&Entry> = keep[keep.len().saturating_sub(max_entries)..].to_vec();
        let dropped = all.len() - keep.len();
        if dropped == 0 {
            return 0;
        }
        let mut text = String::new();
        for e in keep {
            let begin = Line::Begin { id: e.id, at: e.at, actor: e.actor.clone(), what: e.what.clone(), class: e.class, undo: e.undo.clone() };
            text.push_str(&serde_json::to_string(&begin).unwrap_or_default());
            text.push('\n');
            let tail = match e.state {
                State::Done => Some(Line::Commit { id: e.id, at: e.at }),
                State::Aborted => Some(Line::Abort { id: e.id, at: e.at, why: "kept".into() }),
                State::Undone => {
                    text.push_str(&serde_json::to_string(&Line::Commit { id: e.id, at: e.at }).unwrap_or_default());
                    text.push('\n');
                    Some(Line::Undone { id: e.id, at: e.at })
                }
                State::Pending => None,
            };
            if let Some(t) = tail {
                text.push_str(&serde_json::to_string(&t).unwrap_or_default());
                text.push('\n');
            }
        }
        match neri_px::paths::write_atomic_private(&self.path, &text) {
            Ok(()) => dropped,
            Err(e) => {
                eprintln!("neri: could not trim the journal: {e}");
                0
            }
        }
    }
}

/// a record in the person's own journal from a place that cannot do anything about a failure to write it: the failure is said on stderr
pub fn note(actor: &str, what: &str, class: Class, undo: serde_json::Value) {
    if let Err(e) = default().record(actor, what, class, undo) {
        eprintln!("neri: could not write the journal: {e}");
    }
}

/// at the start of the shell: close unfinished transactions and trim the history
pub fn start() {
    let j = default();
    let open = j.recover();
    if !open.is_empty() {
        eprintln!("neri: {} change(s) were interrupted last time and are closed in the journal: {}", open.len(), open.iter().map(|e| e.what.as_str()).collect::<Vec<_>>().join("; "));
    }
    j.prune(KEEP_ENTRIES, KEEP_SECS, now());
}

/// `neri history`: print the journal
pub fn cli(y: &crate::cmd::Sty) -> i32 {
    y.section(&crate::tf!("что было сделано", "what was done", "o que foi feito"));
    let lines = history_text(&default().entries(), 40);
    for l in &lines {
        println!("   {l}");
    }
    if lines.is_empty() {
        println!("   {}", y.dim(&crate::tf!("пока пусто: сюда пишутся изменения, о которых можно пожалеть", "nothing yet: changes you could regret are written here", "nada ainda: as mudanças de que você poderia se arrepender são escritas aqui")));
    }
    println!();
    0
}

/// `neri history`: what was done, newest first, with how reversible it is
pub fn history_text(entries: &[Entry], limit: usize) -> Vec<String> {
    entries
        .iter()
        .rev()
        .take(limit)
        .map(|e| {
            let class = match e.class {
                Class::Reversible => crate::tf!("можно отменить", "can be undone", "pode ser desfeito"),
                Class::Partly => crate::tf!("отменяется частично", "partly undoable", "desfazível em parte"),
                Class::Never => crate::tf!("нельзя отменить", "cannot be undone", "não pode ser desfeito"),
            };
            let state = match e.state {
                State::Done => "",
                State::Pending => " [pending]",
                State::Aborted => " [stopped]",
                State::Undone => " [undone]",
            };
            let t = neri_px::time::local_tm(e.at as i64);
            // the words come from a file: control characters (terminal escapes) never reach the terminal
            let clean = |s: &str| s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>();
            format!("{:04}-{:02}-{:02} {:02}:{:02}  {} ({}, {}){state}", t.year, t.mon, t.day, t.hour, t.min, clean(&e.what), clean(&e.actor), class)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> Journal {
        let d = neri_px::paths::private_tmp(name).unwrap();
        Journal::new(d.join("journal.jsonl"))
    }

    #[test]
    fn a_change_is_begun_then_committed_and_read_back_in_order() {
        let j = tmp("txlog-a");
        let a = j.record("settings", "blur 8 to 14", Class::Reversible, serde_json::json!({"key": "blur", "was": 8})).unwrap();
        let b = j.begin("shell", "log out", Class::Never, serde_json::Value::Null).unwrap();
        j.commit(b).unwrap();
        let e = j.entries();
        assert_eq!(e.iter().map(|x| x.id).collect::<Vec<_>>(), vec![a, b]);
        assert!(e.iter().all(|x| x.state == State::Done));
        assert_eq!(e[0].undo["was"], 8);
        assert_eq!(e[1].class, Class::Never);
        assert!(b > a, "numbers only grow");
    }

    #[test]
    fn a_transaction_the_process_never_finished_is_closed_at_the_next_start() {
        let j = tmp("txlog-b");
        let done = j.record("settings", "colour", Class::Reversible, serde_json::Value::Null).unwrap();
        let open = j.begin("updater", "install an update", Class::Partly, serde_json::json!({"from": "3.4.2"})).unwrap();
        // the process dies here: no commit
        let found = j.recover();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, open);
        assert_eq!(found[0].undo["from"], "3.4.2", "the provider gets what it needs to put things back");
        let e = j.entries();
        assert_eq!(e.iter().find(|x| x.id == done).unwrap().state, State::Done);
        assert_eq!(e.iter().find(|x| x.id == open).unwrap().state, State::Aborted);
        assert!(j.recover().is_empty(), "closed once, not again");
    }

    #[test]
    fn an_undone_change_is_marked_and_not_offered_again() {
        let j = tmp("txlog-f");
        let a = j.record("settings", "one", Class::Reversible, serde_json::json!({"kind": "settings"})).unwrap();
        let b = j.record("shell", "log out", Class::Never, serde_json::json!({"kind": "power"})).unwrap();
        let c = j.record("settings", "two", Class::Reversible, serde_json::json!({"kind": "settings"})).unwrap();
        assert_eq!(j.newest_undoable().unwrap().id, c, "the newest done reversible change");
        j.mark_undone(c).unwrap();
        assert_eq!(j.get(c).unwrap().state, State::Undone);
        assert_eq!(j.newest_undoable().unwrap().id, a, "after undoing two, one is next; a log-out is never offered");
        assert_ne!(j.newest_undoable().map(|e| e.id), Some(b));
        j.mark_undone(a).unwrap();
        assert!(j.newest_undoable().is_none());
        // trimming keeps an undone entry undone
        assert_eq!(j.prune(100, 1_000_000, now()), 0);
        assert_eq!(j.get(a).unwrap().state, State::Undone);
        j.prune(2, 1_000_000, now());
        assert_eq!(j.get(c).unwrap().state, State::Undone);
    }

    #[test]
    fn a_torn_line_does_not_swallow_the_next_entry_and_history_shows_no_escapes() {
        let j = tmp("txlog-g");
        j.record("settings", "one", Class::Reversible, serde_json::Value::Null).unwrap();
        let mut f = std::fs::OpenOptions::new().append(true).open(j.path()).unwrap();
        f.write_all(b"{\"t\":\"begin\",\"id\":9,\"at\":5,\"act").unwrap();
        drop(f);
        let id = j.record("settings", "two\u{1b}[31mred", Class::Reversible, serde_json::Value::Null).unwrap();
        assert_eq!(j.entries().len(), 2, "the entry after the torn line is intact");
        assert!(j.get(id).is_some());
        let text = history_text(&j.entries(), 10).join("\n");
        assert!(!text.contains('\u{1b}'), "{text:?}");
    }

    #[test]
    fn two_writers_never_get_the_same_id_and_a_trim_loses_nothing() {
        let j = std::sync::Arc::new(tmp("txlog-race"));
        let mut hs = vec![];
        for t in 0..4 {
            let j = j.clone();
            hs.push(std::thread::spawn(move || {
                let mut ids = vec![];
                for i in 0..15 {
                    ids.push(j.record("settings", &format!("t{t} n{i}"), Class::Reversible, serde_json::Value::Null).unwrap());
                    if i % 5 == 0 {
                        j.prune(1000, 1_000_000, now());
                    }
                }
                ids
            }));
        }
        let mut all: Vec<u64> = hs.into_iter().flat_map(|h| h.join().unwrap()).collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 60, "every id is its own");
        let e = j.entries();
        assert_eq!(e.len(), 60, "no entry was lost to a trim running at the same time");
        assert!(e.iter().all(|x| x.state == State::Done));
    }

    #[test]
    fn a_line_cut_off_by_a_crash_is_skipped_not_fatal() {
        let j = tmp("txlog-c");
        j.record("settings", "one", Class::Reversible, serde_json::Value::Null).unwrap();
        let mut f = std::fs::OpenOptions::new().append(true).open(j.path()).unwrap();
        f.write_all(b"{\"t\":\"begin\",\"id\":2,\"at\":5,\"act").unwrap();
        drop(f);
        let e = j.entries();
        assert_eq!(e.len(), 1, "the torn line is ignored");
        assert_eq!(j.record("settings", "two", Class::Reversible, serde_json::Value::Null).unwrap(), 2, "writing goes on after it");
    }

    #[test]
    fn the_history_is_trimmed_by_count_and_by_age_and_stays_readable() {
        let j = tmp("txlog-d");
        for i in 0..6 {
            j.record("settings", &format!("change {i}"), Class::Reversible, serde_json::Value::Null).unwrap();
        }
        let t = now();
        assert_eq!(j.prune(4, 1_000_000, t), 2, "the two oldest go");
        let e = j.entries();
        assert_eq!(e.iter().map(|x| x.what.clone()).collect::<Vec<_>>(), vec!["change 2", "change 3", "change 4", "change 5"]);
        assert!(e.iter().all(|x| x.state == State::Done));
        assert_eq!(j.prune(100, 5, t + 3600), 4, "everything is older than the age limit");
        assert!(j.entries().is_empty());
    }

    #[test]
    fn the_journal_is_private_and_the_history_says_what_cannot_be_undone() {
        use std::os::unix::fs::PermissionsExt;
        let j = tmp("txlog-e");
        j.record("shell", "shut down", Class::Never, serde_json::Value::Null).unwrap();
        assert_eq!(std::fs::metadata(j.path()).unwrap().permissions().mode() & 0o777, 0o600);
        let text = history_text(&j.entries(), 10);
        assert_eq!(text.len(), 1);
        assert!(text[0].contains("shut down") && (text[0].contains("cannot be undone") || text[0].contains("нельзя")), "{}", text[0]); // i18n-ok
    }
}
