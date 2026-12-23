//! PackageKit over the system bus (read-only here: refresh the metadata, list the updates). The same calls `pkcon get-updates` makes.
//! Polkit allows refresh and listing for the active session without a password (checked on Fedora 45, 2026-12-08).

use crate::model::{parse_pk_id, Group, Item, Kind};
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedObjectPath;

const DEST: &str = "org.freedesktop.PackageKit";
/// PackageKit's filter bitfield: 1 << PK_FILTER_ENUM_NONE (1)
const FILTER_NONE: u64 = 1 << 1;
/// a transaction that says nothing for this long is given up (a stuck package manager must not hang the page forever)
const LIMIT: Duration = Duration::from_secs(600);

/// why a PackageKit call did not give an answer, in words for the page
#[derive(Debug)]
pub enum PkError {
    /// no PackageKit on this system (the page offers the terminal path)
    Missing,
    /// PackageKit said why (its error code name and text)
    Said(String),
    /// no answer in time
    Timeout,
    Bus(String),
}

impl std::fmt::Display for PkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PkError::Missing => write!(f, "PackageKit is not available on this system"),
            PkError::Said(s) => write!(f, "{s}"),
            PkError::Timeout => write!(f, "the package manager did not answer in time"),
            PkError::Bus(s) => write!(f, "could not talk to PackageKit: {s}"),
        }
    }
}

fn bus(e: zbus::Error) -> PkError {
    let s = e.to_string();
    if s.contains("ServiceUnknown") || s.contains("was not provided by any .service files") {
        PkError::Missing
    } else {
        PkError::Bus(s)
    }
}

/// one transaction: create it, subscribe to its signals, call `method`, collect (info, package id) until Finished
/// called with a package id and its percentage as a transaction runs
type Progress = Box<dyn Fn(&str, u32) + Send>;

fn run<B>(method: &str, body: &B) -> Result<Vec<(u32, String)>, PkError>
where
    B: serde::Serialize + zbus::zvariant::DynamicType + Clone + Send + Sync + 'static,
{
    run_with(method, body, None)
}

/// the same, and every `ItemProgress` (package id, percentage) of the transaction is handed to `on`
fn run_with<B>(method: &str, body: &B, on: Option<Progress>) -> Result<Vec<(u32, String)>, PkError>
where
    B: serde::Serialize + zbus::zvariant::DynamicType + Clone + Send + Sync + 'static,
{
    let (method, body) = (method.to_string(), body.clone());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r = (|| -> Result<Vec<(u32, String)>, PkError> {
            let conn = Connection::system().map_err(bus)?;
            let pk = Proxy::new(&conn, DEST, "/org/freedesktop/PackageKit", DEST).map_err(bus)?;
            let path: OwnedObjectPath = pk.call("CreateTransaction", &()).map_err(bus)?;
            let t = Proxy::new(&conn, DEST, path, "org.freedesktop.PackageKit.Transaction").map_err(bus)?;
            let _: () = t.call("SetHints", &(vec!["interactive=false".to_string()],)).unwrap_or(());
            let signals = t.receive_all_signals().map_err(bus)?;
            let _: () = t.call(method.as_str(), &body).map_err(bus)?;
            let mut out = vec![];
            let mut said = None;
            for m in signals {
                let member = m.header().member().map(|x| x.to_string()).unwrap_or_default();
                match member.as_str() {
                    "Package" => {
                        if let Ok((info, id, _summary)) = m.body().deserialize::<(u32, String, String)>() {
                            out.push((info, id));
                        }
                    }
                    "ItemProgress" => {
                        if let (Some(f), Ok((id, _status, pct))) = (on.as_ref(), m.body().deserialize::<(String, u32, u32)>()) {
                            f(&id, pct);
                        }
                    }
                    "ErrorCode" => {
                        if let Ok((_code, text)) = m.body().deserialize::<(u32, String)>() {
                            said = Some(text);
                        }
                    }
                    "Finished" => break,
                    _ => {}
                }
            }
            match said {
                Some(s) => Err(PkError::Said(s)),
                None => Ok(out),
            }
        })();
        let _ = tx.send(r);
    });
    rx.recv_timeout(LIMIT).unwrap_or(Err(PkError::Timeout))
}

/// download fresh package lists (not the packages): PackageKit's RefreshCache(force = false)
pub fn refresh() -> Result<(), PkError> {
    run("RefreshCache", &(false,)).map(|_| ())
}

/// PackageKit transaction flags: 1 << ONLY_TRUSTED (1) | 1 << ONLY_DOWNLOAD (3): signed packages only, and only into the cache
const DOWNLOAD_ONLY: u64 = (1 << 1) | (1 << 3);

/// download these system updates into PackageKit's cache without installing anything (safe while working); afterwards
/// UpdatePrepared is true and `schedule` can ask for them to be installed at the next restart
pub fn prepare(ids: &[String]) -> Result<(), PkError> {
    if ids.is_empty() {
        return Ok(());
    }
    run("UpdatePackages", &(DOWNLOAD_ONLY, ids.to_vec())).map(|_| ())
}

/// the same, and `on(percent of the whole download)` is called as packages arrive (each package counts equally)
pub fn prepare_with_progress(ids: &[String], on: impl Fn(u32) + Send + 'static) -> Result<(), PkError> {
    if ids.is_empty() {
        return Ok(());
    }
    let n = ids.len() as u32;
    let seen = std::sync::Mutex::new(std::collections::HashMap::<String, u32>::new());
    let cb: Progress = Box::new(move |id, pct| {
        if pct > 100 {
            return; // 101 means "unknown" in PackageKit
        }
        if let Ok(mut m) = seen.lock() {
            m.insert(id.to_string(), pct);
            let sum: u32 = m.values().sum();
            on(sum / n);
        }
    });
    run_with("UpdatePackages", &(DOWNLOAD_ONLY, ids.to_vec()), Some(cb)).map(|_| ())
}

fn offline() -> Result<(Connection, &'static str), PkError> {
    Ok((Connection::system().map_err(bus)?, "org.freedesktop.PackageKit.Offline"))
}

/// (prepared, scheduled): downloaded and waiting; will be installed at the next restart
pub fn offline_state() -> (bool, bool) {
    let Ok((conn, iface)) = offline() else { return (false, false) };
    let Ok(p) = Proxy::new(&conn, DEST, "/org/freedesktop/PackageKit", iface) else { return (false, false) };
    (p.get_property::<bool>("UpdatePrepared").unwrap_or(false), p.get_property::<bool>("UpdateTriggered").unwrap_or(false))
}

/// install the prepared updates at the next restart (the restart itself is the person's: Neri never restarts alone)
pub fn schedule() -> Result<(), PkError> {
    let (conn, iface) = offline()?;
    let p = Proxy::new(&conn, DEST, "/org/freedesktop/PackageKit", iface).map_err(bus)?;
    p.call::<_, _, ()>("Trigger", &("reboot",)).map_err(bus)
}

/// do not install at the next restart after all
pub fn unschedule() -> Result<(), PkError> {
    let (conn, iface) = offline()?;
    let p = Proxy::new(&conn, DEST, "/org/freedesktop/PackageKit", iface).map_err(bus)?;
    p.call::<_, _, ()>("Cancel", &()).map_err(bus)
}

/// what the last restart-time install did: (worked, packages, error text); None when there is no record
pub fn last_result() -> Option<(bool, Vec<String>, String)> {
    let (conn, iface) = offline().ok()?;
    let p = Proxy::new(&conn, DEST, "/org/freedesktop/PackageKit", iface).ok()?;
    let (ok, pkgs, _role, _ms, _code, text): (bool, Vec<String>, u32, u64, u32, String) = p.call("GetResults", &()).ok()?;
    Some((ok, pkgs, text))
}

/// what the distribution offers to update, as items of the System group
pub fn updates() -> Result<Vec<Item>, PkError> {
    let raw = run("GetUpdates", &(FILTER_NONE,))?;
    Ok(raw
        .into_iter()
        .filter_map(|(info, id)| {
            let (name, version, _arch, repo) = parse_pk_id(&id)?;
            Some(Item { group: Group::System, name, version, kind: Kind::from_pk(info), from: repo, id: id.clone() })
        })
        .collect())
}
