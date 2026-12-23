//! neri-updates: what is waiting, for the page, the bar and the terminal (plan UPD, step 1: read only).
//!   neri-updates check [--no-refresh]   ask PackageKit (refreshing its lists first), write the state file, print the sentence
//!   neri-updates check --json           the same, the state as JSON
//!   neri-updates status [--json]        the last state, without asking anyone
//!   neri-updates apply-apps             update the Flatpak apps (system and user), no restart needed
//!   neri-updates prepare                download the system updates (nothing is installed)
//!   neri-updates schedule --yes         install them at the next restart (the restart is yours)
//!   neri-updates unschedule             the next restart installs nothing
//!   neri-updates last                   what the last restart-time update did
use neri_updates::model::{action, sentence, summarize};
use std::path::PathBuf;

use neri_updates::model::UpdState as State;

fn state_path() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"));
    base.join("neri/updates.json")
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn save(s: &State) {
    let p = state_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // private: the list of what is waiting and the package ids are the updater's own record (mode 0600)
    let tmp = p.with_extension("json.new");
    let written = {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new().create(true).write(true).truncate(true).mode(0o600).open(&tmp).and_then(|mut f| f.write_all(serde_json::to_string_pretty(s).unwrap_or_default().as_bytes()))
    };
    match written.and_then(|_| std::fs::rename(&tmp, &p)) {
        Ok(()) => {}
        Err(e) => eprintln!("neri-updates: could not save {}: {e}", p.display()),
    }
}

fn print(s: &State, json: bool) {
    if json {
        println!("{}", serde_json::to_string(s).unwrap_or_default());
        return;
    }
    match &s.error {
        Some(e) => println!("could not check: {e}"),
        None => {
            println!("{}", s.sentence);
            for (g, names, more) in &s.summary.names {
                println!("  {:?}: {}{}", g, names.join(", "), if *more > 0 { format!(" +{more}") } else { String::new() });
            }
            if s.summary.security > 0 {
                println!("  security fixes: {}", s.summary.security);
            }
            if s.summary.restart {
                println!("  needs a restart");
            }
        }
    }
}

fn load() -> State {
    std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// update the apps; the bar moves from `from` to `to` as Flatpak starts each ref
fn apps_stage(from: u8, to: u8) -> bool {
    use neri_updates::progress::{within, write};
    write("apps", from, "Updating apps");
    let ok = neri_updates::local::update_flatpaks_with(|a, b| write("apps", within(from, to, a.saturating_sub(1) * 100 / b.max(1)), &format!("Updating apps {a}/{b}")));
    write("apps", to, "Apps updated");
    ok
}

/// download the system updates (the bar follows PackageKit) and schedule them for the next restart
fn system_stage(from: u8, to: u8) -> bool {
    use neri_updates::progress::{within, write};
    write("system", from, "Downloading system updates");
    let mut st: State = load();
    if st.items.is_empty() || now().saturating_sub(st.checked) > 6 * 3600 {
        match neri_updates::pk::refresh().and_then(|_| neri_updates::pk::updates()) {
            Ok(items) => {
                let summary = summarize(&items);
                st.sentence = sentence(&summary);
                st.action = Some(action(&summary));
                st.summary = summary;
                st.items = items;
                st.checked = now();
            }
            Err(e) => {
                eprintln!("could not check: {e}");
                return false;
            }
        }
    }
    let ids: Vec<String> = st.items.iter().filter(|i| !i.id.is_empty()).map(|i| i.id.clone()).collect();
    if ids.is_empty() {
        return true;
    }
    let r = neri_updates::pk::prepare_with_progress(&ids, move |pct| write("system", within(from, to.saturating_sub(5), pct), "Downloading system updates"));
    if let Err(e) = r {
        eprintln!("could not download: {e}");
        st.error = Some(e.to_string());
        save(&st);
        return false;
    }
    write("system", to.saturating_sub(5), "Preparing the restart");
    // the way back first, as `schedule` does: a snapshot of the system as it is now (snapper; home is not touched)
    let snap = neri_updates::local::snapshot("neri: before the system update");
    if snap.is_some() {
        st.snapshot = snap;
    }
    let ok = neri_updates::pk::schedule().is_ok();
    (st.prepared, st.scheduled) = neri_updates::pk::offline_state();
    st.error = if ok { None } else { Some("could not schedule the install for the next restart".into()) };
    save(&st);
    ok
}

fn finish(ok: bool, what: &str) -> ! {
    neri_updates::progress::write(if ok { "done" } else { "failed" }, if ok { 100 } else { 0 }, if ok { "Done" } else { "Did not finish" });
    let _ = what;
    std::process::exit(if ok { 0 } else { 1 });
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    match args.first().map(String::as_str) {
        Some("check") => {
            let mut st: State = std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let refreshed = if args.iter().any(|a| a == "--no-refresh") { Ok(()) } else { neri_updates::pk::refresh() };
            match refreshed.and_then(|_| neri_updates::pk::updates()) {
                Ok(mut items) => {
                    // apps and firmware: their own tools; a missing tool simply adds nothing
                    items.extend(neri_updates::local::flatpak());
                    items.extend(neri_updates::local::firmware());
                    let summary = summarize(&items);
                    let (prepared, scheduled) = neri_updates::pk::offline_state();
                    st = State { checked: now(), sentence: sentence(&summary), action: Some(action(&summary)), items, summary, error: None, prepared, scheduled, snapshot: st.snapshot, last: neri_updates::pk::last_result().map(|(ok, p, t)| (ok, p.len(), t)) };
                }
                // the last good list stays; the page says the check failed and why
                Err(e) => st.error = Some(e.to_string()),
            }
            save(&st);
            print(&st, json);
            std::process::exit(if st.error.is_some() { 1 } else { 0 });
        }
        Some("prepare") => {
            // download the system updates into PackageKit's cache; installs nothing. The list is asked again when the last check is
            // missing or older than six hours (found in the VM: after a restore there was no list, and «0 downloaded» looked like success)
            let mut st: State = load();
            if st.items.is_empty() || now().saturating_sub(st.checked) > 6 * 3600 {
                match neri_updates::pk::refresh().and_then(|_| neri_updates::pk::updates()) {
                    Ok(items) => {
                        let summary = summarize(&items);
                        st.sentence = sentence(&summary);
                        st.action = Some(action(&summary));
                        st.summary = summary;
                        st.items = items;
                        st.checked = now();
                    }
                    Err(e) => {
                        eprintln!("could not check: {e}");
                        st.error = Some(e.to_string());
                        save(&st);
                        std::process::exit(1);
                    }
                }
            }
            let ids: Vec<String> = st.items.iter().filter(|i| !i.id.is_empty()).map(|i| i.id.clone()).collect();
            if ids.is_empty() {
                println!("no system updates to download");
                save(&st);
                std::process::exit(0);
            }
            match neri_updates::pk::prepare(&ids) {
                Ok(()) => {
                    (st.prepared, st.scheduled) = neri_updates::pk::offline_state();
                    st.error = None;
                    println!("downloaded {} system updates; they install at a restart you choose (neri-updates schedule --yes)", ids.len());
                }
                Err(e) => {
                    st.error = Some(e.to_string());
                    eprintln!("could not download: {e}");
                }
            }
            save(&st);
            std::process::exit(if st.error.is_some() { 1 } else { 0 });
        }
        Some("schedule") => {
            // the next restart installs the prepared updates; only with --yes (the person's decision, never automatic)
            if !args.iter().any(|a| a == "--yes") {
                eprintln!("this makes the next restart install the downloaded updates; run with --yes to do it");
                std::process::exit(2);
            }
            // nothing downloaded: nothing to schedule, and no snapshot is taken for it (found in the VM: an orphan snapshot was left)
            if !neri_updates::pk::offline_state().0 {
                eprintln!("nothing is downloaded yet: run neri-updates prepare first");
                std::process::exit(1);
            }
            // the way back first: a snapshot of the system as it is now (snapper; home is not touched)
            let snap = neri_updates::local::snapshot("neri: before the system update");
            let r = neri_updates::pk::schedule();
            let mut st: State = load();
            if snap.is_some() {
                st.snapshot = snap;
            }
            (st.prepared, st.scheduled) = neri_updates::pk::offline_state();
            save(&st);
            match r {
                Ok(()) => println!("the next restart installs the updates{}", snap.map(|n| format!(" (snapshot {n} taken first)")).unwrap_or_else(|| " (no snapshot: snapper is not set up)".into())),
                Err(e) => {
                    eprintln!("could not schedule: {e}");
                    std::process::exit(1);
                }
            }
        }
        Some("unschedule") => {
            let r = neri_updates::pk::unschedule();
            let mut st: State = load();
            (st.prepared, st.scheduled) = neri_updates::pk::offline_state();
            save(&st);
            if let Err(e) = r {
                eprintln!("could not cancel: {e}");
                std::process::exit(1);
            }
            println!("the next restart installs nothing");
        }
        Some("last") => match neri_updates::pk::last_result() {
            Some((ok, pkgs, text)) => println!("{} · {} packages{}", if ok { "the last restart-time update worked" } else { "the last restart-time update failed" }, pkgs.len(), if text.is_empty() { String::new() } else { format!(" · {text}") }),
            None => println!("no restart-time update on record"),
        },
        Some("apply-apps") => {
            let ok = apps_stage(0, 100);
            finish(ok, "apps");
        }
        // System: download the system updates and make the next restart install them (the restart stays the person's)
        Some("system") => {
            let ok = system_stage(0, 100);
            finish(ok, "system");
        }
        // All: the apps now, then the system updates as above
        Some("all") => {
            let ok = apps_stage(0, 35) & system_stage(35, 100);
            finish(ok, "all");
        }
        Some("status") => {
            let st: State = std::fs::read_to_string(state_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            print(&st, json);
        }
        _ => {
            eprintln!("usage: neri-updates check [--no-refresh] [--json] | status [--json] | apply-apps | prepare | schedule --yes | unschedule | last");
            std::process::exit(2);
        }
    }
}
