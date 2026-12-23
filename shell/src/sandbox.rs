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
    /// SHA-256 of the script text these grants were given for: a script that was replaced or edited since has no grants until the person says yes again
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sha: String,
}

/// places no script may ever be given, even when declared and granted: keys, passwords, the whole home folder, the system's secrets
const NEVER: &[&str] = &["/", "/home", "/root", "/etc", "/var", "/run", "/boot", "/dev", "/proc", "/usr", "/bin", "/sbin", "/lib", "/lib64", "/opt/../etc"];
/// anything UNDER these is refused as well (a prefix, not only the folder itself): the system's secrets and every other user's home
const NEVER_PREFIX: &[&str] = &["/etc", "/root", "/run", "/var/run", "/var/lib", "/var/log", "/boot", "/dev", "/proc", "/home"];
const NEVER_UNDER_HOME: &[&str] = &[".ssh", ".gnupg", ".config", ".local/share/keyrings", ".local/bin", ".mozilla", ".pki", ".password-store", ".cache", ".aws", ".kube", ".docker", ".azure", ".netrc", ".bashrc", ".bash_profile", ".bash_logout", ".zshrc", ".zprofile", ".profile", ".gitconfig", ".git-credentials", ".var"];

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
    // symlinks are followed BEFORE the check: a link inside an allowed folder that points at /run or ~/.ssh gives nothing away. A path that does
    // not exist yet is judged as written
    let real = std::fs::canonicalize(&full).unwrap_or(full);
    let home_real = std::fs::canonicalize(home()).unwrap_or_else(|_| home());
    if NEVER.iter().any(|n| real == Path::new(n)) || real == home() || real == home_real {
        return false;
    }
    // the person's own home is allowed below the secrets; every other place under /home (another user) is not
    let under_home = real.starts_with(&home_real) || real.starts_with(home());
    if !under_home && NEVER_PREFIX.iter().any(|n| real.starts_with(n)) {
        return false;
    }
    for base in [home(), home_real] {
        if let Ok(rel) = real.strip_prefix(&base) {
            if NEVER_UNDER_HOME.iter().any(|n| rel.starts_with(n)) {
                return false;
            }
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

/// does the script say what it needs at all? A script with a `neri-needs:` line (even an empty one) is run in the sandbox; one written before the
/// sandbox existed has no such line and keeps running as it always did (the Privacy page lists these as unrestricted)
pub fn has_header(script_text: &str) -> bool {
    script_text.lines().take(20).any(|l| l.trim().trim_start_matches('#').trim().starts_with("neri-needs:"))
}

/// the permissions of a script that has a header, the way a person can see and change them: (what, asked, granted)
pub fn rows(declared: &Perms, granted: &Perms) -> Vec<(String, bool)> {
    let eff = effective(declared, granted);
    let mut v = vec![];
    if declared.net {
        v.push(("net".to_string(), eff.net));
    }
    if declared.sys {
        v.push(("sys".to_string(), eff.sys));
    }
    for r in &declared.read {
        v.push((format!("read:{r}"), eff.read.contains(r)));
    }
    for w in &declared.write {
        v.push((format!("write:{w}"), eff.write.contains(w)));
    }
    v
}

/// one permission switched on or off in a grant: "net", "sys", "read:/path", "write:/path"
pub fn flip(p: &mut Perms, what: &str) {
    let toggle = |v: &mut Vec<String>, x: &str| {
        if let Some(i) = v.iter().position(|y| y == x) {
            v.remove(i);
        } else {
            v.push(x.to_string());
        }
    };
    match what {
        "net" => p.net = !p.net,
        "sys" => p.sys = !p.sys,
        w => {
            if let Some(x) = w.strip_prefix("read:") {
                toggle(&mut p.read, x);
            } else if let Some(x) = w.strip_prefix("write:") {
                toggle(&mut p.write, x);
            }
        }
    }
}

/// the Privacy page's switch: flip one permission of a script and keep the grant file (private, in the scripts folder)
pub fn toggle_grant(name: &str, what: &str) {
    if !crate::plugins::name_ok(name) {
        return;
    }
    let mut g = granted(name);
    flip(&mut g, what);
    // the grants belong to the script as it is now
    if let Ok(text) = std::fs::read_to_string(crate::plugins::dir().join(name)) {
        g.sha = crate::recolor_tpl::sha256(text.as_bytes());
    }
    let path = grant_path(name);
    if let Some(d) = path.parent() {
        crate::config::mkdirs(d);
    }
    let _ = crate::config::write_state(&path, &serde_json::to_string_pretty(&g).unwrap_or_default(), "the permissions of a script");
}

/// the command for a script of the bar or a widget: sandboxed when it has a header, None (run as before) when it has none. A script that asks to
/// be sandboxed on a machine without bubblewrap does not run at all: failing closed is the point
pub fn for_script(name: &str, script: &Path) -> Option<std::process::Command> {
    let text = std::fs::read_to_string(script).ok()?;
    if !has_header(&text) {
        return None;
    }
    if !bwrap_present() {
        eprintln!("neri: the script {name} asks for the sandbox and bubblewrap is not installed: it is not run");
        return Some(std::process::Command::new("/bin/false"));
    }
    let eff = effective(&declared(&text), &granted_for(name, &text));
    Some(command(script, &eff, &crate::config::state_dir().join("script-cache").join(name)))
}

/// what a script may do: declared AND granted, and never a forbidden path
pub fn effective(declared: &Perms, granted: &Perms) -> Perms {
    let keep = |d: &[String], g: &[String]| -> Vec<String> { d.iter().filter(|x| g.contains(x) && path_ok(x)).cloned().collect() };
    Perms { net: declared.net && granted.net, sys: declared.sys && granted.sys, read: keep(&declared.read, &granted.read), write: keep(&declared.write, &granted.write), sha: String::new() }
}

/// where the grants of a script are kept
pub fn grant_path(name: &str) -> PathBuf {
    crate::dirs::scripts_dir().join(".grants").join(format!("{name}.json"))
}

pub fn granted(name: &str) -> Perms {
    std::fs::read_to_string(grant_path(name)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// the grants of a script that still matches the text they were given for; a changed script gets none (a grant file without a hash, from before
/// this check, is kept until the next switch rewrites it)
pub fn granted_for(name: &str, script_text: &str) -> Perms {
    let g = granted(name);
    if g.sha.is_empty() || g.sha == crate::recolor_tpl::sha256(script_text.as_bytes()) {
        g
    } else {
        Perms::default()
    }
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

/// the one line for a script the sandbox does not hold (no header, or not readable as text)
pub fn unrestricted_note() -> String {
    crate::tf!("без ограничений: у скрипта нет заголовка neri-needs или он не текст, песочница его не держит", "unrestricted: the script has no neri-needs header or is not text, so the sandbox does not hold it", "sem restrições: o script não tem cabeçalho neri-needs ou não é texto, então o sandbox não o limita")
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
    let Ok(bytes) = std::fs::read(&script) else {
        eprintln!("{} {}", crate::tf!("нет скрипта", "no such script", "script inexistente"), script.display());
        return 1;
    };
    // a script that is not text, or has no header, is not held by the sandbox: `check` says so instead of showing an empty list of wishes
    let unrestricted = std::str::from_utf8(&bytes).map_or(true, |t| !has_header(t));
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let want = declared(&text);
    let got = granted_for(name, &text);
    let eff = effective(&want, &got);
    match sub {
        "check" => {
            y.section(name);
            if unrestricted {
                println!("   {}", y.warn(&unrestricted_note()));
            }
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
    fn a_script_without_a_header_or_not_text_is_unrestricted() {
        assert!(std::str::from_utf8(b"#!/bin/sh\necho\n").map_or(true, |t| !has_header(t)));
        assert!(std::str::from_utf8(&[0xff, 0xfe, 0x00]).map_or(true, |t| !has_header(t)));
        assert!(!std::str::from_utf8(b"#!/bin/sh\n# neri-needs: net\n").map_or(true, |t| !has_header(t)));
        assert!(unrestricted_note().contains("neri-needs"));
    }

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
    fn a_header_decides_who_is_sandboxed_and_a_grant_flips_one_permission() {
        assert!(has_header("#!/bin/sh\n# neri-needs: net\n"));
        assert!(has_header("#!/bin/sh\n# neri-needs:\n"), "an empty header still asks for the sandbox: nothing is allowed");
        assert!(!has_header("#!/bin/sh\n# yami-script: old\necho hi\n"), "a script from before the sandbox runs as it did");
        let d = declared("# neri-needs: net, sys, read:/opt/a\n");
        let mut g = Perms::default();
        let none: Vec<(String, bool)> = rows(&d, &g);
        assert_eq!(none, vec![("net".to_string(), false), ("sys".to_string(), false), ("read:/opt/a".to_string(), false)]);
        flip(&mut g, "net");
        flip(&mut g, "read:/opt/a");
        assert_eq!(rows(&d, &g), vec![("net".to_string(), true), ("sys".to_string(), false), ("read:/opt/a".to_string(), true)]);
        flip(&mut g, "net");
        assert!(!g.net, "a second flip takes it back");
        flip(&mut g, "write:/never-declared");
        assert!(rows(&d, &g).iter().all(|(w, _)| w != "write:/never-declared"), "a grant for something it never asked for shows nowhere and counts for nothing");
    }

    #[test]
    fn grants_belong_to_the_script_text_they_were_given_for() {
        let text = "#!/bin/sh\n# neri-needs: net\necho a\n";
        let sha = crate::recolor_tpl::sha256(text.as_bytes());
        let g = Perms { net: true, sha: sha.clone(), ..Default::default() };
        assert_eq!(g.sha, sha);
        // the same text keeps its grant; an edited one would not match the stored hash
        assert_ne!(crate::recolor_tpl::sha256("#!/bin/sh\n# neri-needs: net\necho b\n".as_bytes()), sha);
        assert!(!serde_json::to_string(&Perms::default()).unwrap().contains("sha"), "no hash is written when there is none");
    }

    #[test]
    fn what_a_script_may_do_is_declared_and_granted_and_never_a_secret() {
        let want = Perms { net: true, sys: true, read: vec!["/opt/a".into(), "~/.ssh".into()], write: vec!["/opt/w".into()], ..Default::default() };
        let none = Perms::default();
        assert_eq!(effective(&want, &none), Perms::default(), "declared but not granted: nothing");
        let all = Perms { net: true, sys: false, read: vec!["/opt/a".into(), "~/.ssh".into()], write: vec![], ..Default::default() };
        let e = effective(&want, &all);
        assert!(e.net && !e.sys, "granted what it asked for: the network; /sys was not granted");
        assert_eq!(e.read, vec!["/opt/a"], "~/.ssh is on the never-list even when asked and granted");
        assert!(e.write.is_empty());
        let greedy = Perms { net: true, sys: true, read: vec!["/opt/a".into()], write: vec!["/opt/w".into()], ..Default::default() };
        assert_eq!(effective(&Perms::default(), &greedy), Perms::default(), "granted but never declared: nothing");
    }

    #[test]
    fn paths_that_open_the_home_folder_or_the_system_are_refused() {
        for bad in ["/", "/etc", "/etc/shadow", "/etc/ssh/ssh_host_ed25519_key", "/root/.ssh", "/run/user/1000/bus", "/var/run", "/var/run/docker.sock", "/run", "~", "~/", "~/.ssh", "~/.gnupg/x", "~/.aws/credentials", "~/.kube/config", "~/.bashrc", "~/.local/bin/x", "~/.config/neri", "/home", "/home/someone-else/file", "../x", "relative/path", "/opt/../etc", ""] {
            assert!(!path_ok(bad), "{bad:?}");
        }
        for good in ["/opt/data", "/sys/class/hwmon", "~/Documents/notes.txt", "/usr/share/x"] {
            assert!(path_ok(good), "{good:?}");
        }
    }

    #[test]
    fn a_link_inside_an_allowed_folder_cannot_lead_to_a_secret() {
        let d = neri_px::paths::private_tmp("sandbox-link").unwrap();
        std::os::unix::fs::symlink("/etc", d.join("to-etc")).unwrap();
        std::os::unix::fs::symlink(home().join(".ssh"), d.join("to-ssh")).unwrap();
        assert!(!path_ok(&d.join("to-etc").display().to_string()), "a link to /etc is /etc");
        assert!(!path_ok(&d.join("to-etc/passwd").display().to_string()));
        let _ = std::fs::remove_dir_all(&d); // ignore-ok: test cleanup of its own temp folder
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
