// A memory guard for games. A game that asks for more than the machine can give does not only die: the whole desktop stops answering and the
// person has to hold the power button (Nivalis Nights, a Unity game on a 16 GB laptop, 2026-12-16: it reported 11.7 GB of video memory, the
// session froze for over a minute, nothing was logged). Every game is started in its own cgroup scope (`systemd-run --user --scope`) with a hard
// memory cap that leaves the desktop a reserve, and a small swap allowance (swap thrash is what freezes a machine). A game that goes over is
// stopped by the kernel, alone, and the launcher says why. Only a hard cap: `MemoryHigh` on a process that cannot swap throttles it forever
// without ever stopping it (tested: a 600 MB hog under MemoryHigh 120M ran on, under MemoryMax 180M it was killed at once).

/// what a game may use, in bytes: (memory, swap). The desktop keeps a sixth of the RAM, and at least 1.5 GiB
pub fn limits(total_kib: u64) -> (u64, u64) {
    let total = total_kib * 1024;
    let reserve = (total / 6).max(1536 * 1024 * 1024);
    let mem = total.saturating_sub(reserve).max(512 * 1024 * 1024);
    (mem, (2u64 << 30).min(mem / 2))
}

/// `argv` started in a scope with the limits; the cap in bytes when it was applied. Unchanged when there is no `systemd-run`, or the memory
/// size is unknown (then the game simply runs as before)
pub fn wrap(argv: &[String], total_kib: Option<u64>, have_systemd_run: bool) -> (Vec<String>, Option<u64>) {
    let (Some(total), true) = (total_kib, have_systemd_run) else { return (argv.to_vec(), None) };
    if argv.is_empty() || total == 0 {
        return (argv.to_vec(), None);
    }
    let (mem, swap) = limits(total);
    let mut v: Vec<String> = ["systemd-run", "--user", "--scope", "--quiet", "--collect"].iter().map(|s| s.to_string()).collect();
    v.extend(["-p".into(), format!("MemoryMax={mem}"), "-p".into(), format!("MemorySwapMax={swap}")]);
    v.extend(argv.iter().cloned());
    (v, Some(mem))
}

pub fn mem_total_kib() -> Option<u64> {
    std::fs::read_to_string("/proc/meminfo").ok()?.lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|r| r.trim().trim_end_matches("kB").trim().parse().ok())
}

/// the real thing: this machine's memory, and whether `systemd-run` and a user session are here
pub fn wrap_here(argv: &[String]) -> (Vec<String>, Option<u64>) {
    let have = std::env::var_os("XDG_RUNTIME_DIR").is_some() && std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("systemd-run").is_file()));
    wrap(argv, mem_total_kib(), have)
}

/// the sentence for a game the kernel stopped for going over its memory (the cap in bytes)
pub fn stopped_text(cap: u64, lang: &str) -> String {
    let gb = cap as f64 / (1u64 << 30) as f64;
    match lang {
        l if l.starts_with("ru") => format!("Игра остановлена: ей не хватило отведённой памяти ({gb:.1} ГБ; остальное держит рабочий стол живым). Закройте другие программы или снизьте графику в игре."),
        l if l.starts_with("pt") => format!("O jogo foi parado: passou da memória reservada para ele ({gb:.1} GB; o resto mantém a área de trabalho viva). Feche outros programas ou reduza os gráficos do jogo."),
        _ => format!("The game was stopped: it went over the memory it may use ({gb:.1} GB; the rest keeps the desktop alive). Close other programs or lower the game's graphics."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn the_desktop_keeps_a_reserve_and_a_game_gets_the_rest() {
        let (m16, s16) = limits(16 * 1024 * 1024);
        assert!(m16 < 14 * GIB && m16 > 12 * GIB, "{m16}");
        assert_eq!(s16, 2 * GIB, "swap is small: swap thrash is what freezes a machine");
        let (m4, _) = limits(4 * 1024 * 1024);
        assert!(m4 <= 4 * GIB - 1536 * 1024 * 1024 && m4 >= 2 * GIB, "a 4 GB machine keeps 1.5 GiB for the desktop: {m4}");
        let (m1, s1) = limits(1024 * 1024);
        assert_eq!(m1, 512 * 1024 * 1024, "never less than half a GiB for the game");
        assert!(s1 <= m1);
    }

    #[test]
    fn a_game_is_started_in_a_scope_with_the_caps_and_otherwise_unchanged() {
        let a: Vec<String> = vec!["umu-run".into(), "/g/game.exe".into()];
        let (w, cap) = wrap(&a, Some(16 * 1024 * 1024), true);
        assert_eq!(&w[..5], ["systemd-run", "--user", "--scope", "--quiet", "--collect"]);
        assert!(w.iter().any(|x| x.starts_with("MemoryMax=")) && w.iter().any(|x| x.starts_with("MemorySwapMax=")));
        assert!(!w.iter().any(|x| x.starts_with("MemoryHigh")), "only a hard cap");
        assert_eq!(&w[w.len() - 2..], ["umu-run", "/g/game.exe"], "the game's own command last, untouched");
        assert!(cap.is_some());
        // no systemd-run, or unknown memory: as before
        assert_eq!(wrap(&a, Some(16 * 1024 * 1024), false), (a.clone(), None));
        assert_eq!(wrap(&a, None, true), (a.clone(), None));
        assert_eq!(wrap(&[], Some(1), true).1, None);
    }

    #[test]
    fn the_sentence_names_the_cap_in_the_persons_language() {
        assert!(stopped_text(12 * GIB, "en_US.UTF-8").contains("12.0 GB"));
        assert!(stopped_text(12 * GIB, "ru_RU.UTF-8").contains("ГБ"));
        assert!(stopped_text(12 * GIB, "pt_BR").contains("memória"));
    }

    #[test]
    fn this_machines_memory_is_read() {
        assert!(mem_total_kib().is_some_and(|k| k > 100_000));
    }

    /// the real thing, on a small pretend machine (1 GiB: the cap becomes 512 MiB): a program that keeps allocating is stopped by the kernel,
    /// alone, quickly. Skipped where there is no user systemd session (a bare CI image)
    #[test]
    fn a_hog_under_the_guard_is_stopped_and_the_machine_is_fine() {
        // available only if a scope can really be made: tools/test.sh gives the tests a throwaway runtime directory with no user bus
        let have = std::process::Command::new("systemd-run").args(["--user", "--scope", "--quiet", "--collect", "true"]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success());
        if !have {
            return;
        }
        let hog = "b=[]\nimport time\nfor i in range(120):\n    x=bytearray(10*1024*1024)\n    for j in range(0,len(x),4096): x[j]=1\n    b.append(x); time.sleep(0.01)\nprint('survived')";
        let (argv, cap) = wrap(&["python3".to_string(), "-c".to_string(), hog.to_string()], Some(1024 * 1024), true);
        assert_eq!(cap, Some(512 * 1024 * 1024));
        let mut child = std::process::Command::new(&argv[0]).args(&argv[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().unwrap();
        let t0 = std::time::Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            if t0.elapsed().as_secs() > 30 {
                let _ = child.kill();
                panic!("the hog was not stopped within 30 s");
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        use std::os::unix::process::ExitStatusExt;
        assert!(!status.success(), "it must not finish: it asked for 1.2 GB under a 512 MB cap");
        assert!(status.signal().is_some() || status.code() == Some(137), "killed: {status:?}");
    }
}
