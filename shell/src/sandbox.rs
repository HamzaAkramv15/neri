// The script sandbox (K-17, ADR 0009): a script that Neri did not write runs with only the permissions it declared AND the person granted.
// A script says what it needs in its first lines: `# neri-needs: sys, net, read:/some/path, write:~/some/path`. What it may really do is the
// intersection of that and the grants the person gave (`~/.config/neri/scripts/.grants/NAME.json`, written by the consent screen of the Privacy
// page; no grant file means no permission). The sandbox is bubblewrap: no network, no home folder, no session bus, no display, a private
// /tmp, and the process dies with its parent. This first slice is the planner and the runner with tests; the bar and widget runner switches
// to it together with the consent screen, so no script of the owner's stops working before they can say yes.
// i18n: tf!

use std::path::{Path, PathBuf};

/// what a script asks for in its header, or what a person granted
#[derive(Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Perms {
    /// the network (one more hole: ask for it by name)
    #[serde(default)]
    pub net: bool,
    /// /sys, read only (temperatures, fans, batteries)
    #[serde(default)]
    pub sys: bool,
    /// extra paths to read
    #[serde(default)]
    pub read: Vec<String>,
    /// extra paths to write
    #[serde(default)]
    pub write: Vec<String>,
}

/// places no script may ever be given, even when declared and granted: keys, passwords, the whole home folder, the system's secrets
const NEVER: &[&str] = &["/", "/home", "/root", "/etc", "/etc/shadow", "/etc/sudoers", "/var", "/run", "/boot", "/dev", "/proc"];
const NEVER_UNDER_HOME: &[&str] = &[".ssh", ".gnupg", ".config", ".local/share/keyrings", ".mozilla", ".pki", ".password-store", ".cache"];

fn home() -> PathBuf {
    neri_px::paths::home()
}

fn expand(p: &str) -> Option<PathBuf> {
    let p = p.trim();
    let full = if let Some(rest) = p.strip_prefix("~/") { home().join(rest) } else { PathBuf::from(p) };
    (full.is_absolute() && !full.components().any(|c| matches!(c, std::path::Component::ParentDir))).then_some(full)
}

/// may this path be handed to a script at all (an absolute path with no `..`, not a place on the never-list, not a secret under the home folder)
pub fn path_ok(p: &str) -> bool {
    let Some(full) = expand(p) else { return false };
    if NEVER.iter().any(|n| full == Path::new(n)) {
        return false;
    }
    if full == home() {
        return false;
    }
    if let Ok(rel) = full.strip_prefix(home()) {
        if NEVER_UNDER_HOME.iter().any(|n| rel.starts_with(n)) {
            return false;
        }
    }
    true
}

/// the header of a script: `# neri-needs: net, sys, read:/path, write:~/path` (in the first 20 lines; several lines add up)
pub fn declared(script_text: &str) -> Perms {
    let mut p = Perms::default();
    for line in script_text.lines().take(20) {
        let Some(rest) = line.trim().trim_start_matches('#').trim().strip_prefix("neri-needs:") else { continue };
        for item in rest.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            match item {
                "net" => p.net = true,
                "sys" => p.sys = true,
                _ => {
                    if let Some(x) = item.strip_prefix("read:") {
                        p.read.push(x.trim().to_string());
                    } else if let Some(x) = item.strip_prefix("write:") {
                        p.write.push(x.trim().to_string());
                    }
                }
            }
        }
    }
    p
}

/// what a script may do: declared AND granted, and never a forbidden path
pub fn effective(declared: &Perms, granted: &Perms) -> Perms {
    let keep = |d: &[String], g: &[String]| -> Vec<String> { d.iter().filter(|x| g.contains(x) && path_ok(x)).cloned().collect() };
    Perms { net: declared.net && granted.net, sys: declared.sys && granted.sys, read: keep(&declared.read, &granted.read), write: keep(&declared.write, &granted.write) }
}

/// where the grants of a script are kept
pub fn grant_path(name: &str) -> PathBuf {
    crate::dirs::scripts_dir().join(".grants").join(format!("{name}.json"))
}

pub fn granted(name: &str) -> Perms {
    std::fs::read_to_string(grant_path(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// the bubblewrap arguments for one script run (before the program itself); `cache` is the only place it can write by default
pub fn plan(script: &Path, perms: &Perms, cache: &Path) -> Vec<String> {
    let s = |x: &str| x.to_string();
    let mut a: Vec<String> = vec![s("--unshare-all"), s("--die-with-parent"), s("--new-session"), s("--clearenv")];
    if perms.net {
        a.push(s("--share-net"));
    }
    // the system programs a script needs, read only; usrmerge links are made the way the host has them
    for d in ["/usr", "/lib", "/lib64", "/bin", "/sbin"] {
        let p = Path::new(d);
        match std::fs::read_link(p) {
            Ok(target) => a.extend([s("--symlink"), target.display().to_string(), s(d)]),
            Err(_) if p.exists() => a.extend([s("--ro-bind"), s(d), s(d)]),
            Err(_) => {}
        }
    }
    for f in ["/etc/localtime", "/etc/ld.so.cache", "/etc/nsswitch.conf", "/etc/passwd", "/etc/group"] {
        if Path::new(f).exists() {
            a.extend([s("--ro-bind"), s(f), s(f)]);
        }
    }
    if perms.net {
        for f in ["/etc/resolv.conf", "/etc/hosts", "/etc/ssl", "/etc/pki"] {
            if Path::new(f).exists() {
                a.extend([s("--ro-bind"), s(f), s(f)]);
            }
        }
    }
    a.extend([s("--proc"), s("/proc"), s("--dev"), s("/dev"), s("--tmpfs"), s("/tmp")]);
    if perms.sys {
        a.extend([s("--ro-bind"), s("/sys"), s("/sys")]);
    }
    for r in &perms.read {
        if let Some(p) = expand(r).filter(|_| path_ok(r)).filter(|p| p.exists()) {
            a.extend([s("--ro-bind"), p.display().to_string(), p.display().to_string()]);
        }
    }
    for w in &perms.write {
        if let Some(p) = expand(w).filter(|_| path_ok(w)).filter(|p| p.exists()) {
            a.extend([s("--bind"), p.display().to_string(), p.display().to_string()]);
        }
    }
    a.extend([s("--ro-bind"), script.display().to_string(), s("/script"), s("--bind"), cache.display().to_string(), s("/cache")]);
    for (k, v) in [("HOME", "/cache"), ("PATH", "/usr/bin:/bin"), ("LANG", "C.UTF-8"), ("TMPDIR", "/tmp")] {
        a.extend([s("--setenv"), s(k), s(v)]);
    }
    a.extend([s("--chdir"), s("/cache"), s("--"), s("/script")]);
    a
}

pub fn bwrap_present() -> bool {
    neri_px::paths::find_exe("bwrap").is_some()
}

/// a command that runs `script` inside the sandbox with `perms`; the cache folder is made
pub fn command(script: &Path, perms: &Perms, cache: &Path) -> std::process::Command {
    crate::config::mkdirs(cache);
    let mut c = std::process::Command::new("bwrap");
    c.args(plan(script, perms, cache));
    c
}

/// `neri sandbox check NAME` and `neri sandbox run NAME`
pub fn cli(y: &crate::cmd::Sty, args: &[&str]) -> i32 {
    let (Some(sub), Some(name)) = (args.first().copied(), args.get(1).copied()) else {
        eprintln!("neri sandbox check NAME | run NAME   (NAME is a script in ~/.config/neri/scripts)");
        return 2;
    };
    if !crate::plugins::name_ok(name) {
        eprintln!("{} {name}", crate::tf!("недопустимое имя скрипта:", "not a valid script name:", "nome de script inválido:"));
        return 2;
    }
    let script = crate::plugins::dir().join(name);
    let Ok(text) = std::fs::read_to_string(&script) else {
        eprintln!("{} {}", crate::tf!("нет скрипта", "no such script", "script inexistente"), script.display());
        return 1;
    };
    let want = declared(&text);
    let got = granted(name);
    let eff = effective(&want, &got);
    match sub {
        "check" => {
            y.section(name);
            let line = |what: &str, asked: bool, ok: bool| println!("   {} {what:<14} {}", if !asked { y.dim("·") } else if ok { y.ok("✓") } else { y.warn("✕") }, y.dim(&if !asked { crate::tf!("не просит", "not asked", "não pede") } else if ok { crate::tf!("разрешено", "allowed", "permitido") } else { crate::tf!("просит, но не разрешено", "asked, not granted", "pedido, não concedido") }));
            line("network", want.net, eff.net);
            line("/sys", want.sys, eff.sys);
            for r in &want.read {
                line(&format!("read {r}"), true, eff.read.contains(r));
            }
            for w in &want.write {
                line(&format!("write {w}"), true, eff.write.contains(w));
            }
            println!("   {}", y.dim(&if bwrap_present() { crate::tf!("песочница: bubblewrap найден", "sandbox: bubblewrap found", "sandbox: bubblewrap encontrado") } else { crate::tf!("песочница: bubblewrap не найден (поставьте пакет bubblewrap)", "sandbox: bubblewrap not found (install the bubblewrap package)", "sandbox: bubblewrap não encontrado (instale o pacote bubblewrap)") }));
            println!();
            0
        }
        "run" => {
            if !bwrap_present() {
                eprintln!("{}", crate::tf!("нужен bubblewrap (пакет bubblewrap)", "bubblewrap is needed (the bubblewrap package)", "o bubblewrap é necessário (pacote bubblewrap)"));
                return 1;
            }
            let cache = crate::config::state_dir().join("script-cache").join(name);
            match command(&script, &eff, &cache).status() {
                Ok(s) => s.code().unwrap_or(1),
                Err(e) => {
                    eprintln!("neri: {e}");
                    1
                }
            }
        }
        _ => {
            eprintln!("neri sandbox check NAME | run NAME");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_says_what_it_needs_in_its_header() {
        let p = declared("#!/bin/sh\n# neri-needs: net, sys, read:/sys/class/hwmon, write:~/.cache/x\n# neri-needs: read:/opt/data\necho hi\n");
        assert!(p.net && p.sys);
        assert_eq!(p.read, vec!["/sys/class/hwmon", "/opt/data"]);
        assert_eq!(p.write, vec!["~/.cache/x"]);
        assert_eq!(declared("#!/bin/sh\necho hi\n"), Perms::default(), "no header, no permission");
        assert_eq!(declared(&format!("{}# neri-needs: net\n", "\n".repeat(30))), Perms::default(), "only the first lines count");
    }

    #[test]
    fn what_a_script_may_do_is_declared_and_granted_and_never_a_secret() {
        let want = Perms { net: true, sys: true, read: vec!["/opt/a".into(), "~/.ssh".into()], write: vec!["/opt/w".into()] };
        let none = Perms::default();
        assert_eq!(effective(&want, &none), Perms::default(), "declared but not granted: nothing");
        let all = Perms { net: true, sys: false, read: vec!["/opt/a".into(), "~/.ssh".into()], write: vec![] };
        let e = effective(&want, &all);
        assert!(e.net && !e.sys, "granted what it asked for: the network; /sys was not granted");
        assert_eq!(e.read, vec!["/opt/a"], "~/.ssh is on the never-list even when asked and granted");
        assert!(e.write.is_empty());
        let greedy = Perms { net: true, sys: true, read: vec!["/opt/a".into()], write: vec!["/opt/w".into()] };
        assert_eq!(effective(&Perms::default(), &greedy), Perms::default(), "granted but never declared: nothing");
    }

    #[test]
    fn paths_that_open_the_home_folder_or_the_system_are_refused() {
        for bad in ["/", "/etc", "/etc/shadow", "~", "~/", "~/.ssh", "~/.gnupg/x", "~/.config/neri", "/home", "../x", "relative/path", "/opt/../etc", ""] {
            assert!(!path_ok(bad), "{bad:?}");
        }
        for good in ["/opt/data", "/sys/class/hwmon", "~/Documents/notes.txt", "/usr/share/x"] {
            assert!(path_ok(good), "{good:?}");
        }
    }

    #[test]
    fn the_plan_shuts_everything_it_was_not_asked_to_open() {
        let a = plan(Path::new("/x/s.sh"), &Perms::default(), Path::new("/c"));
        for must in ["--unshare-all", "--die-with-parent", "--new-session", "--clearenv"] {
            assert!(a.iter().any(|x| x == must), "{must}");
        }
        assert!(!a.iter().any(|x| x == "--share-net"), "no network by default");
        assert!(!a.windows(3).any(|w| w[0] == "--ro-bind" && w[1] == "/sys"), "no /sys by default");
        assert!(!a.iter().any(|x| x.contains("XDG_RUNTIME_DIR") || x.contains("/run/user")), "no session bus, no display");
        let joined = a.join(" ");
        assert!(joined.contains("--ro-bind /x/s.sh /script") && joined.ends_with("-- /script"));
        let n = plan(Path::new("/x/s.sh"), &Perms { net: true, sys: true, ..Default::default() }, Path::new("/c"));
        assert!(n.iter().any(|x| x == "--share-net") && n.windows(3).any(|w| w[0] == "--ro-bind" && w[1] == "/sys"));
    }

    /// the real thing: a script is run in bubblewrap; its home is private, the network is closed and what it was granted is open
    #[test]
    fn a_script_in_the_sandbox_sees_no_home_folder_and_no_network() {
        if !bwrap_present() {
            eprintln!("no bwrap: the live sandbox test is skipped");
            return;
        }
        let d = neri_px::paths::private_tmp("sandbox-live").unwrap();
        let script = d.join("probe.sh");
        let marker = home().join(".neri-sandbox-test-marker");
        let _ = std::fs::write(&marker, "x"); // ignore-ok: test marker file
        std::fs::write(&script, format!("#!/bin/sh\nif [ -e '{}' ]; then echo HOME-VISIBLE; else echo home-hidden; fi\nif [ -e /sys/class ]; then echo SYS-VISIBLE; else echo sys-hidden; fi\ncat /proc/net/dev 2>/dev/null | grep -c ':' | sed 's/^/ifaces /'\n", marker.display())).unwrap();
        crate::config::chmod(&script, 0o755);
        let cache = d.join("cache");
        let run = |p: &Perms| {
            let out = command(&script, p, &cache).output().expect("bwrap runs");
            String::from_utf8_lossy(&out.stdout).to_string()
        };
        let closed = run(&Perms::default());
        let _ = std::fs::remove_file(&marker); // ignore-ok: test marker file
        assert!(closed.contains("home-hidden"), "{closed}");
        assert!(closed.contains("sys-hidden"), "{closed}");
        assert!(closed.contains("ifaces 1") || closed.contains("ifaces 0"), "only a loopback at most: {closed}");
        let open = run(&Perms { sys: true, ..Default::default() });
        assert!(open.contains("SYS-VISIBLE"), "a granted /sys is there: {open}");
    }
}
