// Игровые ускорители, которые уже есть в системе: находятся и включаются сами, на любом дистрибутиве.
// - ntsync (/dev/ntsync, ядро 6.14+): PROTON_USE_NTSYNC=1 для Proton через rules.kdl;
// - GameMode (gamemoded на сессионной шине): pid игры в фокусе регистрируется, пока она в
//   фокусе, — без `gamemoderun %command%` в каждой игре.
// Системное (планировщик, лимиты кадров) не трогаем: это дело игры, MangoHud и самой системы.
// `neri doctor games` показывает, что есть, и одну команду, которая добавит недостающее.
// i18n: inline pairs

use crate::cmd::Sty;
use std::path::Path;

/// что есть в системе
#[derive(Clone, Debug, Default)]
pub struct Probe {
    pub ntsync: bool,
    /// модуль есть, но не загружен
    pub ntsync_mod: bool,
    pub gamemode: bool,
    pub ppd: bool,
    pub mangohud: bool,
    /// видеокарты по sysfs и выключена ли дискретная прошивкой (gpu.rs)
    pub gpu: crate::gpu::Report,
    /// драйверы, которые есть, но не работают (gpu.rs): пусто, если нет карты NVIDIA или всё в порядке
    pub drivers: Vec<crate::gpu::DriverIssue>,
    /// есть asusctl: тогда в подсказке точная команда
    pub asusctl: bool,
}

pub fn probe() -> Probe {
    let which = crate::doctor::which;
    let rel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let kmod = |m: &str| {
        let dir = Path::new("/lib/modules").join(rel.trim());
        // в modules.dep — все модули, которые ядро может загрузить
        std::fs::read_to_string(dir.join("modules.dep")).map(|t| t.lines().any(|l| l.split(':').next().unwrap_or("").contains(&format!("/{m}.ko")))).unwrap_or(false)
    };
    Probe {
        ntsync: Path::new("/dev/ntsync").exists(),
        ntsync_mod: !Path::new("/dev/ntsync").exists() && kmod("ntsync"),
        gamemode: which("gamemoded"),
        ppd: which("powerprofilesctl") || which("tuned-adm"),
        mangohud: which("mangohud"),
        gpu: crate::gpu::scan(Path::new("/")),
        drivers: crate::gpu::check_drivers(Path::new("/"), &rel),
        asusctl: which("asusctl"),
    }
}

/// строки для rules.kdl (внутри `environment { }`)
pub fn env_kdl(set: &crate::config::Settings, l: &mut Vec<String>) {
    if set.game_ntsync && Path::new("/dev/ntsync").exists() {
        l.push("    PROTON_USE_NTSYNC \"1\"".into());
    }
}

/// игра в фокусе, зарегистрированная в GameMode
#[derive(Default)]
pub struct Boost {
    pub pid: Option<u32>,
}

/// сменился фокус игры: зарегистрировать / снять в GameMode. Вызовы D-Bus — в нити: поток
/// Wayland никогда не ждёт демонов
pub fn focus(set: &crate::config::Settings, b: &mut Boost, pid: Option<u32>) {
    let old = std::mem::replace(&mut b.pid, pid);
    if old == pid || !set.game_gamemode {
        return;
    }
    let mut ops = vec![];
    if let Some(p) = old {
        ops.push(("UnregisterGame", p));
    }
    if let Some(p) = pid {
        ops.push(("RegisterGame", p));
    }
    send(ops);
}

/// очередь вызовов GameMode и флаг «нить работает»: одна нить на очередь, в порядке смены фокуса
/// (две нити могли бы снять игру раньше, чем зарегистрировать, и она осталась бы в GameMode)
static QUEUE: std::sync::Mutex<(std::collections::VecDeque<(&'static str, u32)>, bool)> = std::sync::Mutex::new((std::collections::VecDeque::new(), false));

fn send(ops: Vec<(&'static str, u32)>) {
    let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    q.0.extend(ops);
    if std::mem::replace(&mut q.1, true) {
        return;
    }
    drop(q);
    std::thread::spawn(|| {
        let c = zbus::blocking::Connection::session().ok();
        loop {
            let op = {
                let mut q = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                match q.0.pop_front() {
                    Some(op) => op,
                    None => {
                        q.1 = false;
                        return;
                    }
                }
            };
            if let Some(c) = &c {
                let _ = c.call_method(Some("com.feralinteractive.GameMode"), "/com/feralinteractive/GameMode", Some("com.feralinteractive.GameMode"), op.0, &(op.1 as i32));
            }
        }
    });
}

/// what a Windows game (Proton) needs on this system, found without running anything (GX2: the read-only half; the provisioning asks first)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Runtime {
    pub steam: bool,
    pub umu: bool,
    pub gamescope: bool,
    pub xwayland_satellite: bool,
    /// the 32-bit Vulkan loader: many Windows games (and Steam itself) are 32-bit
    pub lib32_vulkan: bool,
    /// the newest Proton runner found: Steam's compatibilitytools.d or Neri's own folder
    pub runner: Option<String>,
}

/// `root`: the system root ("/"), `home`: the home folder, `on_path`: is a program on PATH (the three are parameters so that fake trees test it)
pub fn runtime_at(root: &Path, home: &Path, on_path: &dyn Fn(&str) -> bool) -> Runtime {
    let lib32 = ["usr/lib/libvulkan.so.1", "usr/lib32/libvulkan.so.1", "usr/lib/i386-linux-gnu/libvulkan.so.1", "lib/i386-linux-gnu/libvulkan.so.1"].iter().any(|p| root.join(p).exists());
    // a runner is a folder with a `proton` file in it; the newest name wins (GE-Proton10-4 over GE-Proton10-3)
    let mut runners: Vec<String> = vec![];
    for d in [".local/share/Steam/compatibilitytools.d", ".steam/root/compatibilitytools.d", ".local/share/neri/runners"] {
        if let Ok(rd) = std::fs::read_dir(home.join(d)) {
            for e in rd.flatten() {
                if e.path().join("proton").exists() {
                    runners.push(e.file_name().to_string_lossy().to_string());
                }
            }
        }
    }
    runners.sort_by_key(|n| n.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u32>().ok()).collect::<Vec<_>>());
    let steam = on_path("steam") || home.join(".local/share/Steam").is_dir() || home.join(".var/app/com.valvesoftware.Steam").is_dir();
    Runtime { steam, umu: on_path("umu-run"), gamescope: on_path("gamescope"), xwayland_satellite: on_path("xwayland-satellite"), lib32_vulkan: lib32, runner: runners.pop() }
}

/// packages that make up the missing parts, for the family of the package manager `pm` ("pacman", "dnf", "apt", …); umu and the runner are not
/// packages everywhere: they come from Neri's own signed download (asked first), so they are not in this list
pub fn runtime_packages(rt: &Runtime, pm: &str) -> Vec<&'static str> {
    let mut v = vec![];
    let fam = |arch: &'static str, fedora: &'static str, debian: &'static str| match pm {
        "pacman" => arch,
        "dnf" => fedora,
        "apt" => debian,
        _ => "",
    };
    if !rt.gamescope {
        v.push("gamescope");
    }
    if !rt.lib32_vulkan {
        v.push(fam("lib32-vulkan-icd-loader lib32-mesa", "vulkan-loader.i686 mesa-vulkan-drivers.i686 mesa-dri-drivers.i686", "libvulkan1:i386 mesa-vulkan-drivers:i386"));
    }
    if !rt.steam {
        v.push("steam");
    }
    v.retain(|p| !p.is_empty());
    v
}

/// пакетный менеджер дистрибутива — для подсказки одной строкой
fn pm() -> Option<(&'static str, &'static str)> {
    let w = crate::doctor::which;
    [("pacman", "sudo pacman -S --needed"), ("dnf", "sudo dnf install"), ("apt", "sudo apt install"), ("zypper", "sudo zypper install"), ("xbps-install", "sudo xbps-install"), ("apk", "sudo apk add"), ("emerge", "sudo emerge")]
        .into_iter()
        .find(|(b, _)| w(b))
}

/// имена пакетов: одинаковые во всех семействах, куда ставится neri
fn pkg(what: &str) -> &'static str {
    match what {
        "gamemode" => "gamemode",
        "mangohud" => "mangohud",
        _ => "",
    }
}

/// `neri doctor games`
pub fn doctor(y: &Sty) -> i32 {
    let p = probe();
    let set = crate::config::Settings::load();
    y.section(&crate::tf!("игры: что есть в системе", "games: what this system has", "jogos: o que este sistema tem"));
    let mark = |ok: bool| if ok { y.ok("✓") } else { y.warn("·") };
    // видеокарты: шина → драйвер → Vulkan, и что из этого не так
    println!("   {}", y.dim(&crate::tf!("видеокарты:", "graphics:", "placas de vídeo:")));
    for g in &p.gpu.gpus {
        println!("   {} {:<24}{}", mark(g.driver.is_some()), g.pci, y.dim(&format!("{} · {}", g.vendor, g.driver.clone().unwrap_or_else(|| crate::tf!("драйвер не загружен", "no driver loaded", "sem driver")))));
    }
    if p.gpu.asus_dgpu_disabled == Some(true) {
        println!("   {} {:<24}{}", y.warn("·"), "asus dgpu_disable", y.dim(&crate::tf!("1: дискретная карта выключена прошивкой", "1: the dedicated card is switched off by the firmware", "1: a placa dedicada está desligada pelo firmware")));
    }
    let vk = if crate::doctor::which("vulkaninfo") { std::process::Command::new("vulkaninfo").arg("--summary").output().ok().map(|o| crate::gpu::vulkan_devices(&String::from_utf8_lossy(&o.stdout))) } else { None };
    match &vk {
        Some(v) => println!("   {} {:<24}{}", mark(!v.is_empty()), "Vulkan", y.dim(&v.join(" · "))),
        None => println!("   {} {:<24}{}", y.warn("·"), "Vulkan", y.dim(&crate::tf!("vulkaninfo не установлен: проверить нельзя", "vulkaninfo is not installed: cannot check", "vulkaninfo não instalado: não dá para verificar"))),
    }
    let gv = crate::gpu::verdict(&p.gpu, vk.as_deref());
    match crate::gpu::message(&gv, p.asusctl, set.game_gpu_eco_ok) {
        Some((true, text)) => println!("   {} {}\n", y.warn("!"), text),
        Some((false, text)) => println!("   {} {}\n", y.dim("·"), y.dim(&text)),
        None => println!(),
    }
    for i in &p.drivers {
        println!("   {} {}", y.warn("!"), crate::gpu::driver_message(i).1);
    }
    if !p.drivers.is_empty() {
        println!();
    }
    // what a game gets for each choice (the launcher sets exactly these): the system's own table when switcheroo-control answers
    let sw = crate::gpu::switcheroo();
    println!("   {} {}", y.dim(&crate::tf!("на какой карте идёт игра:", "which card a game runs on:", "em que placa o jogo roda:")), y.dim(if sw.is_some() { "switcheroo-control" } else { "neri" }));
    for c in [crate::gpu::Choice::Auto, crate::gpu::Choice::Integrated, crate::gpu::Choice::Discrete] {
        let e = crate::gpu::launch_env(&p.gpu, &gv, c, sw.as_deref());
        let what = match (&e.why, e.vars.is_empty()) {
            (crate::gpu::Why::DiscreteUnavailable(_), _) => crate::tf!("недоступна: игра пойдёт на той, что работает", "not available: the game runs on the one that works", "indisponível: o jogo roda na que funciona"),
            (_, true) => crate::tf!("ничего не нужно", "nothing to set", "nada a definir"),
            _ => e.vars.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "),
        };
        println!("   {} {:<24}{}", y.ok("·"), c.as_str(), y.dim(&what));
    }
    println!();
    let mut missing: Vec<&str> = vec![];
    let row = |ok: bool, name: &str, note: String| println!("   {} {:<24}{}", mark(ok), name, y.dim(&note));
    row(p.ntsync, "ntsync", if p.ntsync {
        if set.game_ntsync { crate::tf!("Proton получает PROTON_USE_NTSYNC=1", "Proton gets PROTON_USE_NTSYNC=1", "Proton recebe PROTON_USE_NTSYNC=1") } else { crate::tf!("выключено в настройках → игры", "off in settings → games", "desativado em configurações → jogos") }
    } else if p.ntsync_mod {
        crate::tf!("модуль есть, не загружен: sudo modprobe ntsync; навсегда: echo ntsync | sudo tee /etc/modules-load.d/ntsync.conf", "the module is there but not loaded: sudo modprobe ntsync; for good: echo ntsync | sudo tee /etc/modules-load.d/ntsync.conf", "o módulo existe, mas não está carregado: sudo modprobe ntsync; para persistir: echo ntsync | sudo tee /etc/modules-load.d/ntsync.conf")
    } else {
        crate::tf!("нужно ядро 6.14+ с ntsync", "needs a 6.14+ kernel with ntsync", "requer kernel 6.14+ com ntsync")
    });
    row(p.gamemode, "gamemode", if p.gamemode { crate::tf!("игра в фокусе регистрируется сама", "the focused game is registered by itself", "o jogo em foco é registrado automaticamente") } else { missing.push("gamemode"); crate::tf!("не установлен", "not installed", "não instalado") });
    row(p.ppd, "power profiles", if p.ppd { crate::tf!("«производительность» на время игры", "«performance» while you play", "«desempenho» enquanto você joga") } else { crate::tf!("нет power-profiles-daemon или tuned-ppd", "no power-profiles-daemon or tuned-ppd", "power-profiles-daemon ou tuned-ppd ausente") });
    row(p.mangohud, "MangoHud", if p.mangohud { crate::tf!("конфиг в цветах палитры (если он не твой)", "a config in the palette colours (unless it is your own)", "uma configuração com as cores da paleta (exceto se for personalizada)") } else { missing.push("mangohud"); crate::tf!("не установлен", "not installed", "não instalado") });
    // your games: the first step that fails for each (the launcher answers; nothing here knows how a game starts)
    if crate::doctor::which("neri-game") {
        println!("   {}", y.dim(&crate::tf!("твои игры:", "your games:", "seus jogos:")));
        let o = std::process::Command::new("neri-game").arg("doctor").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
        for l in o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default().lines() {
            println!("   {l}");
        }
        println!();
    }
    // Windows games: what Proton needs (found by looking, nothing is run or downloaded)
    let rt = runtime_at(Path::new("/"), &neri_px::paths::home(), &crate::doctor::which);
    println!("   {}", y.dim(&crate::tf!("Windows-игры (Proton):", "Windows games (Proton):", "jogos de Windows (Proton):")));
    let no = || crate::tf!("не найдено", "not found", "não encontrado");
    row(rt.steam, "Steam", if rt.steam { crate::tf!("найден", "found", "encontrado") } else { no() });
    row(rt.umu, "umu-launcher", if rt.umu { crate::tf!("найден", "found", "encontrado") } else { crate::tf!("не найден: Neri скачает сам, с проверкой подписи, спросив тебя", "not found: Neri downloads it, signature-checked, after asking you", "não encontrado: o Neri baixa, com verificação de assinatura, depois de perguntar") });
    row(rt.runner.is_some(), "Proton", rt.runner.clone().unwrap_or_else(|| crate::tf!("нет раннера (Proton-GE): скачивается так же, с твоего согласия", "no runner (Proton-GE): downloaded the same way, with your consent", "sem runner (Proton-GE): baixado do mesmo modo, com o seu consentimento")));
    row(rt.gamescope, "gamescope", if rt.gamescope { crate::tf!("найден", "found", "encontrado") } else { no() });
    row(rt.lib32_vulkan, "32-bit Vulkan", if rt.lib32_vulkan { crate::tf!("найден", "found", "encontrado") } else { crate::tf!("нет 32-битного Vulkan: многие игры и сам Steam не запустятся", "no 32-bit Vulkan: many games and Steam itself will not start", "sem Vulkan de 32 bits: muitos jogos e o próprio Steam não iniciam") });
    row(rt.xwayland_satellite, "xwayland-satellite", if rt.xwayland_satellite { crate::tf!("найден", "found", "encontrado") } else { no() });
    if let Some((cmd, pk)) = pm().map(|(b, c)| (c, runtime_packages(&rt, b))) {
        if !pk.is_empty() {
            println!("\n   {} {}", y.dim(&crate::tf!("для Windows-игр добавить:", "for Windows games add:", "para jogos de Windows adicionar:")), y.bold(&format!("{cmd} {}", pk.join(" "))));
        }
    }
    println!();
    if !missing.is_empty() {
        if let Some((_, cmd)) = pm() {
            let pk: Vec<&str> = missing.iter().map(|m| pkg(m)).filter(|p| !p.is_empty()).collect();
            println!("\n   {} {}", y.dim(&crate::tf!("добавить:", "add:", "adicionar:")), y.bold(&format!("{cmd} {}", pk.join(" "))));
        }
    }
    println!();
    0
}

#[cfg(test)]
mod runtime_tests {
    use super::*;

    fn dir(tag: &str) -> std::path::PathBuf {
        neri_px::paths::private_tmp(tag).unwrap()
    }
    fn touch(root: &Path, rel: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    }

    #[test]
    fn a_bare_system_lacks_everything_and_the_packages_are_named_per_family() {
        let (root, home) = (dir("neri-rt-root"), dir("neri-rt-home"));
        let rt = runtime_at(&root, &home, &|_| false);
        assert_eq!(rt, Runtime::default());
        assert_eq!(runtime_packages(&rt, "dnf"), vec!["gamescope", "vulkan-loader.i686 mesa-vulkan-drivers.i686 mesa-dri-drivers.i686", "steam"]);
        assert_eq!(runtime_packages(&rt, "pacman")[1], "lib32-vulkan-icd-loader lib32-mesa");
        assert_eq!(runtime_packages(&rt, "apt")[1], "libvulkan1:i386 mesa-vulkan-drivers:i386");
        // a family we have no 32-bit names for gets the ones it does have, not a blank
        assert_eq!(runtime_packages(&rt, "zypper"), vec!["gamescope", "steam"]);
        for p in [root, home] {
            let _ = std::fs::remove_dir_all(p);
        }
    }

    #[test]
    fn what_is_there_is_found_and_the_newest_runner_wins() {
        let (root, home) = (dir("neri-rt-root2"), dir("neri-rt-home2"));
        touch(&root, "usr/lib/libvulkan.so.1");
        touch(&home, ".local/share/Steam/compatibilitytools.d/GE-Proton9-27/proton");
        touch(&home, ".local/share/Steam/compatibilitytools.d/GE-Proton10-4/proton");
        touch(&home, ".local/share/Steam/compatibilitytools.d/GE-Proton10-10/proton");
        touch(&home, ".local/share/Steam/compatibilitytools.d/not-a-runner/readme");
        let rt = runtime_at(&root, &home, &|p| p == "gamescope" || p == "umu-run");
        assert!(rt.lib32_vulkan && rt.gamescope && rt.umu && rt.steam, "{rt:?}");
        assert!(!rt.xwayland_satellite);
        assert_eq!(rt.runner.as_deref(), Some("GE-Proton10-10"), "10-10 is newer than 10-4 and 9-27 (numbers, not text order)");
        assert_eq!(runtime_packages(&rt, "dnf"), Vec::<&str>::new(), "nothing to add");
        for p in [root, home] {
            let _ = std::fs::remove_dir_all(p);
        }
    }
}
