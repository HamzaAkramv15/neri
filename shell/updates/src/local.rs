//! Apps (Flatpak) and firmware (fwupd): read through their own commands, which already speak to their system services.
//! Read only; both answer «nothing» rather than an error when the tool is not installed.

use crate::model::{Group, Item, Kind};
use std::process::{Command, Stdio};

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(cmd).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

/// `flatpak remote-ls --updates` lines: «name\tapplication\tversion\tbranch\torigin»; the same runtime listed for several
/// branches or arches counts once
pub fn parse_flatpak(out: &str) -> Vec<Item> {
    let mut v: Vec<Item> = vec![];
    for l in out.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        if p.len() < 5 || p[1].is_empty() {
            continue;
        }
        let name = if p[0].trim().is_empty() { p[1] } else { p[0] }.trim().to_string();
        let version = if p[2].trim().is_empty() { p[3] } else { p[2] }.trim().to_string();
        if v.iter().any(|i| i.name == name && i.version == version) {
            continue;
        }
        v.push(Item { group: Group::Apps, name, version, kind: Kind::Normal, from: p[4].trim().to_string(), id: String::new() });
    }
    v
}

/// Flatpak updates of the system and of this user
pub fn flatpak() -> Vec<Item> {
    let cols = "--columns=name,application,version,branch,origin";
    let mut all = String::new();
    for scope in [["remote-ls", "--system", "--updates", cols], ["remote-ls", "--user", "--updates", cols]] {
        all.push_str(&run("flatpak", &scope).unwrap_or_default());
    }
    parse_flatpak(&all)
}

/// update every Flatpak (system and user), without questions; true when both runs ended well. The system run may ask for a
/// password through the desktop's polkit agent
pub fn update_flatpaks() -> bool {
    update_flatpaks_with(|_, _| {})
}

/// the same, and `on(done, total)` is called as Flatpak starts each ref (it prints «Updating 2/5…»); the two scopes count separately
pub fn update_flatpaks_with(on: impl Fn(u32, u32)) -> bool {
    use std::io::{BufRead, BufReader};
    let mut ok = true;
    for scope in ["--system", "--user"] {
        let child = Command::new("flatpak").args(["update", scope, "-y", "--noninteractive"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
        let Ok(mut child) = child else {
            ok = false;
            continue;
        };
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).split(b'\r').flatten().flat_map(|c| String::from_utf8_lossy(&c).lines().map(str::to_string).collect::<Vec<_>>()) {
                if let Some((a, b)) = crate::progress::flatpak_step(&line) {
                    on(a, b);
                }
            }
        }
        ok &= child.wait().map(|s| s.success()).unwrap_or(false);
    }
    ok
}

/// a snapper snapshot of / («important», kept by the cleanup longer); None when snapper or its config is missing or the
/// user is not allowed (ALLOW_USERS). Home is not in it: going back never touches the person's files
pub fn snapshot(desc: &str) -> Option<u32> {
    let o = Command::new("snapper").args(["-c", "root", "create", "-c", "number", "-p", "-d", desc, "--userdata", "important=yes"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !o.status.success() {
        return None;
    }
    String::from_utf8_lossy(&o.stdout).trim().parse().ok()
}

/// `fwupdmgr get-updates --json`: devices with a newer release (the vendor's summary is shown on the page later)
pub fn parse_fwupd(json: &str) -> Vec<Item> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] };
    v["Devices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let r = d["Releases"].as_array()?.first()?;
            Some(Item { group: Group::Firmware, name: d["Name"].as_str()?.to_string(), version: r["Version"].as_str().unwrap_or("").to_string(), kind: if r["Urgency"].as_str() == Some("critical") || r["Urgency"].as_str() == Some("high") { Kind::Important } else { Kind::Normal }, from: d["Vendor"].as_str().unwrap_or("").to_string(), id: String::new() })
        })
        .collect()
}

pub fn firmware() -> Vec<Item> {
    run("fwupdmgr", &["get-updates", "--json", "--no-unreported-check", "--no-metadata-check"]).map(|o| parse_fwupd(&o)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flatpak_lines_count_each_update_once_with_its_human_name() {
        let out = "Color Picker\tnl.hjdskes.gcolor3\t2.4.0\tstable\tfedora\nMesa\torg.fedoraproject.Platform.GL.default\t\tf45\tfedora\nMesa\torg.fedoraproject.Platform.GL.default\t\tf45\tfedora\n\tcom.example.NoName\t1.0\tstable\tflathub\nbroken line\n";
        let v = parse_flatpak(out);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].name, "Color Picker");
        assert_eq!(v[1].version, "f45", "a runtime without a version shows its branch");
        assert_eq!(v[2].name, "com.example.NoName");
        assert!(v.iter().all(|i| i.group == Group::Apps));
    }

    #[test]
    fn fwupd_devices_with_releases_become_firmware_items() {
        let j = r#"{"Devices":[{"Name":"Touchpad","Vendor":"ELAN","Releases":[{"Version":"1.2","Urgency":"high"}]},{"Name":"Nothing new","Releases":[]}]}"#;
        let v = parse_fwupd(j);
        assert_eq!(v.len(), 1);
        assert_eq!((v[0].name.as_str(), v[0].kind, v[0].group), ("Touchpad", Kind::Important, Group::Firmware));
        assert!(parse_fwupd(r#"{"Devices":[]}"#).is_empty());
        assert!(parse_fwupd("not json").is_empty());
    }
}
