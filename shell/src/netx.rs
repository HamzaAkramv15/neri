// Settings -> network, the parts beyond the Wi-Fi list: saved networks (forget, connect automatically), airplane mode, a hotspot, VPN,
// the cable and other links with IP and speed, the metered switch. Everything NetworkManager says arrives through `nmcli -t` and goes
// through the pure parsers below (escaped colons, empty fields, English forced by net.rs); every action runs on its own thread and
// hands the new state to the event loop as `Msg::Net`, like net.rs does. VPN secrets are never asked for and never shown.

use crate::app::Msg;
use crate::net::{fields, nm_err, NetState};
use calloop::channel::Sender;
use std::collections::HashMap;
use std::process::Command;

/// the profile the shell's hotspot lives in (it is not listed among the saved networks)
pub const HOTSPOT_CON: &str = "neri-hotspot";

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Conn {
    pub name: String,
    pub uuid: String,
    pub kind: String,
    pub auto: bool,
    pub active: bool,
    pub dev: String,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct SavedWifi {
    pub uuid: String,
    pub name: String,
    pub auto: bool,
    pub active: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct VpnConn {
    pub uuid: String,
    pub name: String,
    /// "vpn" or "wireguard"
    pub kind: String,
    pub active: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Link {
    pub dev: String,
    /// device type: ethernet, wifi, bridge…
    pub kind: String,
    /// connected, disconnected, unavailable…
    pub state: String,
    pub conn: String,
    pub uuid: String,
    pub ip: String,
    /// «1000 Mb/s», empty when NetworkManager does not know
    pub speed: String,
    pub metered: bool,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Hotspot {
    pub ssid: String,
    pub pass: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NetOp {
    /// uuid, connect automatically
    Auto(String, bool),
    Forget(String),
    /// airplane mode on (true) or off
    Airplane(bool),
    HotspotOn,
    HotspotOff,
    /// uuid, connect (true) or disconnect
    Vpn(String, bool),
    /// uuid, device, metered
    Metered(String, String, bool),
}

fn yes(s: &str) -> bool {
    s.trim() == "yes"
}

/// `nmcli -t -f NAME,UUID,TYPE,AUTOCONNECT,ACTIVE,DEVICE connection show`
pub fn parse_conns(out: &str) -> Vec<Conn> {
    out.lines()
        .map(fields)
        .filter(|f| f.len() >= 5 && !f[1].is_empty())
        .map(|f| Conn { name: f[0].clone(), uuid: f[1].clone(), kind: f[2].clone(), auto: yes(&f[3]), active: yes(&f[4]), dev: f.get(5).cloned().unwrap_or_default() })
        .collect()
}

pub fn saved_wifi(c: &[Conn]) -> Vec<SavedWifi> {
    c.iter().filter(|c| c.kind == "802-11-wireless" && c.name != HOTSPOT_CON).map(|c| SavedWifi { uuid: c.uuid.clone(), name: c.name.clone(), auto: c.auto, active: c.active }).collect()
}

pub fn vpns(c: &[Conn]) -> Vec<VpnConn> {
    c.iter().filter(|c| c.kind == "vpn" || c.kind == "wireguard").map(|c| VpnConn { uuid: c.uuid.clone(), name: c.name.clone(), kind: c.kind.clone(), active: c.active }).collect()
}

/// `nmcli -t -f WIFI,WWAN radio`: «enabled:enabled». Airplane mode is both radios off (a missing one does not count)
pub fn parse_radio(out: &str) -> (bool, bool) {
    let f = fields(out.lines().next().unwrap_or(""));
    (f.first().is_some_and(|x| x == "enabled"), f.get(1).is_some_and(|x| x == "enabled"))
}

/// one line `key:value` of a terse listing; the value is unescaped, the key loses its `[n]` index
fn kv(l: &str) -> Option<(String, String)> {
    let (k, v) = l.split_once(':')?;
    let k = k.split('[').next().unwrap_or(k);
    Some((k.to_string(), v.replace("\\:", ":").replace("\\\\", "\\")))
}

/// `nmcli -t -f GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,CAPABILITIES.SPEED,IP4.ADDRESS device show`: one block per device
pub fn parse_device_show(out: &str) -> Vec<Link> {
    let mut v: Vec<Link> = Vec::new();
    for l in out.lines() {
        let Some((k, val)) = kv(l) else { continue };
        if k == "GENERAL.DEVICE" {
            v.push(Link { dev: val, ..Default::default() });
            continue;
        }
        let Some(cur) = v.last_mut() else { continue };
        match k.as_str() {
            "GENERAL.TYPE" => cur.kind = val,
            // «100 (connected)»
            "GENERAL.STATE" => cur.state = val.split_once('(').map(|(_, r)| r.trim_end_matches(')').to_string()).unwrap_or(val),
            "GENERAL.CONNECTION" => cur.conn = if val == "--" { String::new() } else { val },
            "CAPABILITIES.SPEED" => cur.speed = if val.is_empty() || val == "unknown" || val == "--" { String::new() } else { val },
            // the first address only; the prefix length is noise on a page like this
            "IP4.ADDRESS" if cur.ip.is_empty() => cur.ip = val.split('/').next().unwrap_or("").to_string(),
            _ => {}
        }
    }
    v
}

/// `nmcli -t -f connection.uuid,connection.metered connection show uuid A uuid B`: uuid -> metered (yes and guess-yes count)
pub fn parse_metered(out: &str) -> HashMap<String, bool> {
    let (mut m, mut uuid) = (HashMap::new(), String::new());
    for l in out.lines() {
        match kv(l) {
            Some((k, v)) if k == "connection.uuid" => uuid = v,
            Some((k, v)) if k == "connection.metered" && !uuid.is_empty() => {
                m.insert(std::mem::take(&mut uuid), v.contains("yes"));
            }
            _ => {}
        }
    }
    m
}

/// `nmcli -t -s -f 802-11-wireless.ssid,802-11-wireless-security.psk connection show id neri-hotspot`
pub fn parse_hotspot(out: &str) -> Option<Hotspot> {
    let (mut h, mut got) = (Hotspot::default(), false);
    for l in out.lines() {
        match kv(l) {
            Some((k, v)) if k == "802-11-wireless.ssid" => {
                h.ssid = v;
                got = true;
            }
            Some((k, v)) if k == "802-11-wireless-security.psk" => h.pass = v,
            _ => {}
        }
    }
    (got && !h.ssid.is_empty()).then_some(h)
}

/// VPN failures in plain words. Never the raw text: it can name servers or keys
pub fn vpn_reason(raw: &str) -> &'static str {
    let l = raw.to_lowercase();
    let any = |ks: &[&str]| ks.iter().any(|k| l.contains(k));
    if any(&["secrets were required", "no secrets", "password", "authentication"]) {
        "VPN просит пароль или ключ: введи его в «все подключения»"
    } else if any(&["timeout expired", "timed out", "took too long"]) {
        "VPN не ответил вовремя: проверь сервер и сеть"
    } else if any(&["no suitable device", "not available", "unmanaged"]) {
        "для VPN нет сети: сначала подключись к Wi-Fi или кабелю"
    } else if any(&["plugin", "not installed", "service"]) {
        "для этого VPN не хватает модуля NetworkManager"
    } else {
        "VPN не подключился: проверь настройки в «все подключения»"
    }
}

fn nmx(bin: &str) -> Command {
    let mut c = Command::new(bin);
    c.env("LC_ALL", "C").env("LANG", "C");
    c
}

fn out(bin: &str, args: &[&str]) -> String {
    nmx(bin).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
}

/// everything this file adds to a NetState; a handful of nmcli calls, always off the event loop
pub fn fill(bin: &str, s: &mut NetState) {
    let conns = parse_conns(&out(bin, &["-t", "-f", "NAME,UUID,TYPE,AUTOCONNECT,ACTIVE,DEVICE", "connection", "show"]));
    s.saved = saved_wifi(&conns);
    s.vpns = vpns(&conns);
    let (wifi, wwan) = parse_radio(&out(bin, &["-t", "-f", "WIFI,WWAN", "radio"]));
    s.airplane = !wifi && !wwan;
    let devs = parse_device_show(&out(bin, &["-t", "-f", "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,CAPABILITIES.SPEED,IP4.ADDRESS", "device", "show"]));
    s.wifi_dev = devs.iter().find(|d| d.kind == "wifi").map(|d| d.dev.clone()).unwrap_or_default();
    let mut links: Vec<Link> = devs.into_iter().filter(|d| !matches!(d.kind.as_str(), "loopback" | "wifi-p2p" | "wireguard" | "tun" | "bridge" | "") && d.state != "unmanaged").collect();
    // the connection behind each link, then one call for all their metered values
    for l in &mut links {
        if let Some(c) = conns.iter().find(|c| c.active && c.dev == l.dev && c.name != HOTSPOT_CON) {
            l.uuid = c.uuid.clone();
        }
    }
    let ids: Vec<&str> = links.iter().filter(|l| !l.uuid.is_empty()).map(|l| l.uuid.as_str()).collect();
    if !ids.is_empty() {
        let mut a = vec!["-t", "-f", "connection.uuid,connection.metered", "connection", "show"];
        for i in &ids {
            a.extend(["uuid", i]);
        }
        let m = parse_metered(&out(bin, &a));
        for l in &mut links {
            l.metered = m.get(&l.uuid).copied().unwrap_or(false);
        }
    }
    s.links = links;
    s.hotspot = None;
    if conns.iter().any(|c| c.active && c.name == HOTSPOT_CON) {
        s.hotspot = parse_hotspot(&out(bin, &["-t", "-s", "-f", "802-11-wireless.ssid,802-11-wireless-security.psk", "connection", "show", "id", HOTSPOT_CON]));
    }
}

/// a generated name for the hotspot: «Neri-4821»
pub fn hotspot_name() -> String {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    format!("Neri-{:04}", (n / 1000) % 10000)
}

/// the nmcli arguments of the hotspot; no password in them (anyone can read a command line): nmcli makes one and we read it back
pub fn hotspot_args(dev: &str, ssid: &str) -> Vec<String> {
    ["device", "wifi", "hotspot", "ifname", dev, "con-name", HOTSPOT_CON, "ssid", ssid].iter().map(|s| s.to_string()).collect()
}

/// run one action. Err is a plain sentence (the Russian text is the translation key)
pub fn execute(bin: &str, op: &NetOp, wifi_dev: &str) -> Result<(), String> {
    let run = |args: &[&str]| -> Result<(), String> { run_args(bin, args) };
    match op {
        NetOp::Auto(u, on) => run(&["connection", "modify", "uuid", u, "connection.autoconnect", if *on { "yes" } else { "no" }]),
        NetOp::Forget(u) => run(&["connection", "delete", "uuid", u]),
        NetOp::Airplane(on) => run(&["radio", "all", if *on { "off" } else { "on" }]),
        NetOp::HotspotOn => {
            if wifi_dev.is_empty() {
                return Err("адаптера wi-fi нет: точку доступа не включить".into());
            }
            // an old profile of ours would be a second one of the same name
            let _ = nmx(bin).args(["connection", "delete", "id", HOTSPOT_CON]).output();
            let a = hotspot_args(wifi_dev, &hotspot_name());
            let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
            run_args(bin, &a).map_err(|e| if e.is_empty() { "точка доступа не включилась".to_string() } else { e })
        }
        NetOp::HotspotOff => run(&["connection", "down", "id", HOTSPOT_CON]),
        NetOp::Vpn(u, up) => {
            let r = if *up { nmx(bin).args(["-w", "40", "connection", "up", "uuid", u]).output() } else { nmx(bin).args(["connection", "down", "uuid", u]).output() };
            match r {
                Ok(o) if o.status.success() => Ok(()),
                Ok(o) => Err(vpn_reason(&String::from_utf8_lossy(&o.stderr)).into()),
                Err(_) => Err("nmcli не найден".into()),
            }
        }
        NetOp::Metered(u, dev, on) => {
            run(&["connection", "modify", "uuid", u, "connection.metered", if *on { "yes" } else { "no" }])?;
            // the running connection takes it over without a reconnect
            if !dev.is_empty() {
                let _ = nmx(bin).args(["device", "reapply", dev]).output();
            }
            Ok(())
        }
    }
}

fn run_args(bin: &str, args: &[&str]) -> Result<(), String> {
    match nmx(bin).args(args).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(nm_err(&String::from_utf8_lossy(&o.stderr))),
        Err(_) => Err("nmcli не найден".into()),
    }
}

/// start an action: the page shows «working» at once, the thread answers with the new state and the plain error, if any
pub fn start(op: NetOp, tx: Sender<Msg>, mut cur: NetState) {
    cur.busy = true;
    cur.msg = String::new();
    let dev = cur.wifi_dev.clone();
    let _ = tx.send(Msg::Net(cur));
    std::thread::spawn(move || {
        let r = execute("nmcli", &op, &dev);
        let mut s = crate::net::query_wifi(false);
        if let Err(e) = r {
            s.msg = e;
        }
        let _ = tx.send(Msg::Net(s));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connection_list_with_escaped_colons_and_empty_fields() {
        let c = parse_conns("Home\\: 5G:aaa-1:802-11-wireless:yes:yes:wlan0\nWired connection 1:bbb-2:802-3-ethernet:yes:no:\nwork vpn:ccc-3:vpn:no:no:\nwg0:ddd-4:wireguard:no:yes:wg0\nneri-hotspot:eee-5:802-11-wireless:no:no:\nbroken line\n:::::\n");
        assert_eq!(c.len(), 5);
        assert_eq!(c[0].name, "Home: 5G");
        assert!(c[0].auto && c[0].active);
        assert_eq!(c[1].dev, "");
        let w = saved_wifi(&c);
        assert_eq!(w.len(), 1, "the hotspot profile is not a saved network");
        assert_eq!(w[0].uuid, "aaa-1");
        let v = vpns(&c);
        assert_eq!(v.iter().map(|x| (x.name.as_str(), x.kind.as_str(), x.active)).collect::<Vec<_>>(), [("work vpn", "vpn", false), ("wg0", "wireguard", true)]);
    }

    #[test]
    fn radio_state_and_airplane() {
        assert_eq!(parse_radio("enabled:enabled\n"), (true, true));
        assert_eq!(parse_radio("disabled:disabled\n"), (false, false));
        assert_eq!(parse_radio("disabled:missing\n"), (false, false));
        assert_eq!(parse_radio(""), (false, false));
    }

    #[test]
    fn device_show_blocks() {
        let o = "GENERAL.DEVICE:enp3s0\nGENERAL.TYPE:ethernet\nGENERAL.STATE:100 (connected)\nGENERAL.CONNECTION:Wired connection 1\nCAPABILITIES.SPEED:1000 Mb/s\nIP4.ADDRESS[1]:192.168.1.20/24\nIP4.ADDRESS[2]:10.0.0.2/8\n\nGENERAL.DEVICE:wlan0\nGENERAL.TYPE:wifi\nGENERAL.STATE:20 (unavailable)\nGENERAL.CONNECTION:--\nCAPABILITIES.SPEED:unknown\n\nGENERAL.DEVICE:lo\nGENERAL.TYPE:loopback\nGENERAL.STATE:10 (unmanaged)\nGENERAL.CONNECTION:--\nIP4.ADDRESS[1]:127.0.0.1/8\n";
        let d = parse_device_show(o);
        assert_eq!(d.len(), 3);
        assert_eq!((d[0].dev.as_str(), d[0].state.as_str(), d[0].conn.as_str(), d[0].ip.as_str(), d[0].speed.as_str()), ("enp3s0", "connected", "Wired connection 1", "192.168.1.20", "1000 Mb/s"));
        assert_eq!((d[1].conn.as_str(), d[1].speed.as_str(), d[1].ip.as_str(), d[1].state.as_str()), ("", "", "", "unavailable"));
        assert_eq!(d[2].state, "unmanaged");
        assert!(parse_device_show("IP4.ADDRESS[1]:1.2.3.4/24\n").is_empty(), "a line before any device is ignored");
    }

    #[test]
    fn metered_values_by_uuid() {
        let m = parse_metered("connection.uuid:a\nconnection.metered:yes\nconnection.uuid:b\nconnection.metered:unknown\nconnection.uuid:c\nconnection.metered:guess-yes\nconnection.metered:no\n");
        assert_eq!(m.get("a"), Some(&true));
        assert_eq!(m.get("b"), Some(&false));
        assert_eq!(m.get("c"), Some(&true));
    }

    #[test]
    fn hotspot_name_and_password_read_back() {
        let h = parse_hotspot("802-11-wireless.ssid:Neri-1234\n802-11-wireless-security.psk:ab\\:cd12\n").unwrap();
        assert_eq!((h.ssid.as_str(), h.pass.as_str()), ("Neri-1234", "ab:cd12"));
        assert!(parse_hotspot("").is_none());
        assert!(parse_hotspot("802-11-wireless.ssid:\n").is_none());
    }

    #[test]
    fn hotspot_command_has_no_password_and_a_generated_name() {
        let a = hotspot_args("wlan0", "Neri-0042");
        assert!(a.iter().all(|x| !x.contains("password")));
        assert_eq!(a[..4], ["device", "wifi", "hotspot", "ifname"]);
        let n = hotspot_name();
        assert!(n.starts_with("Neri-") && n.len() == 9, "{n}");
    }

    #[test]
    fn vpn_errors_never_echo_the_raw_text() {
        assert!(vpn_reason("Error: Connection activation failed: Secrets were required, but not provided: vpn.secrets.password=hunter2").contains("пароль")); // i18n-ok
        assert!(!vpn_reason("Error: ... password=hunter2").contains("hunter2"));
        assert!(vpn_reason("Error: Timeout expired (40 seconds)").contains("вовремя")); // i18n-ok
        assert!(vpn_reason("Error: No suitable device found for this connection").contains("нет сети")); // i18n-ok
        assert!(vpn_reason("something odd").contains("не подключился")); // i18n-ok
    }

    #[test]
    fn common_failures_in_plain_words() {
        use crate::net::nm_reason;
        assert!(nm_reason("Error: Connection activation failed: (7) Secrets were required, but not provided.").unwrap().contains("пароль")); // i18n-ok
        assert!(nm_reason("Error: No network with SSID 'x' found.").unwrap().contains("не найдена")); // i18n-ok
        assert!(nm_reason("Error: Connection activation failed: IP configuration could not be reserved (no available address, timeout, etc.)").unwrap().contains("адрес")); // i18n-ok
        assert!(nm_reason("Error: Connection activation failed: Wi-Fi device does not support AP mode").unwrap().contains("точки доступа")); // i18n-ok
        assert!(nm_reason("Error: No suitable device found for this connection.").unwrap().contains("адаптера")); // i18n-ok
    }

    /// a stand-in nmcli: logs its arguments, fails for the words in FAIL
    fn stub(dir: &std::path::Path, fail_with: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join("nmcli");
        let log = dir.join("log");
        let body = format!("#!/bin/sh\necho \"$*\" >> {}\ncase \"$*\" in *hotspot*|*\" up \"*) if [ -n \"{fail_with}\" ]; then echo \"{fail_with}\" >&2; exit 4; fi;; esac\nexit 0\n", log.display());
        std::fs::write(&p, body).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.display().to_string()
    }

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("neri-netx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn actions_run_the_right_commands() {
        let d = tmp("ok");
        let bin = stub(&d, "");
        for op in [NetOp::Auto("u1".into(), false), NetOp::Forget("u2".into()), NetOp::Airplane(true), NetOp::Airplane(false), NetOp::HotspotOn, NetOp::HotspotOff, NetOp::Vpn("v1".into(), true), NetOp::Vpn("v1".into(), false), NetOp::Metered("u3".into(), "wlan0".into(), true)] {
            assert!(execute(&bin, &op, "wlan0").is_ok(), "{op:?}");
        }
        let log = std::fs::read_to_string(d.join("log")).unwrap();
        for want in ["connection modify uuid u1 connection.autoconnect no", "connection delete uuid u2", "radio all off", "radio all on", "device wifi hotspot ifname wlan0 con-name neri-hotspot ssid Neri-", "connection down id neri-hotspot", "-w 40 connection up uuid v1", "connection down uuid v1", "connection modify uuid u3 connection.metered yes", "device reapply wlan0"] {
            assert!(log.contains(want), "missing `{want}` in:\n{log}");
        }
        assert!(!log.contains("password"));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
    }

    #[test]
    fn failures_become_plain_sentences() {
        let d = tmp("fail");
        let bin = stub(&d, "Error: Connection activation failed: Wi-Fi device does not support AP mode");
        let e = execute(&bin, &NetOp::HotspotOn, "wlan0").unwrap_err();
        assert!(e.contains("точки доступа"), "{e}"); // i18n-ok
        assert!(execute(&bin, &NetOp::HotspotOn, "").unwrap_err().contains("адаптера")); // i18n-ok
        let bin2 = stub(&d, "Error: Connection activation failed: Secrets were required, but not provided: password=hunter2");
        let e = execute(&bin2, &NetOp::Vpn("v".into(), true), "").unwrap_err();
        assert!(!e.contains("hunter2") && e.contains("пароль"), "{e}"); // i18n-ok
        assert!(execute("/nonexistent/nmcli", &NetOp::Forget("x".into()), "").unwrap_err().contains("nmcli"));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup
    }
}
