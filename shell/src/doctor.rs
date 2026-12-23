// `neri doctor` и `neri status`: что есть в системе и что работает. Шелл без внешних программ не
// падает — просто гаснет то, чему они нужны; doctor говорит, что именно и почему.
// Службы D-Bus — кто держит имя (процесс по pid), а не «есть ли пакет».
// i18n: inline pairs

use neri_px::paths::pids;
use crate::cmd::Sty;

/// программа → для чего (RU, EN); true — без неё не работает основное
pub(crate) const DEPS: &[(&str, &str, &str, bool)] = &[
    ("niri", "композитор", "the compositor", true),
    ("setsid", "запуск программ", "launching programs", true),
    ("grim", "скриншоты, шторка", "screenshots, the curtain", false),
    ("wl-copy", "буфер обмена", "clipboard", false),
    ("wl-paste", "буфер обмена", "clipboard", false),
    ("gio", "телефоны и сеть в файлах (gvfs)", "phones and network in files (gvfs)", false),
    ("cliphist", "история буфера", "clipboard history", false),
    ("pactl", "звук", "sound", false),
    ("parec", "визуализатор музыки", "music visualizer", false),
    ("playerctl", "музыка в баре", "music in the bar", false),
    ("nmcli", "Wi-Fi", "Wi-Fi", false),
    ("brightnessctl", "яркость с клавиш", "brightness keys", false),
    ("fc-match", "шрифты", "fonts", false),
    ("curl", "обложки музыки из сети", "album covers from the web", false),
    ("xdg-open", "открыть файл настроек", "opening the settings file", false),
    ("ffmpegthumbnailer", "миниатюры видео в файлах", "video thumbnails in files", false),
    ("bsdtar", "архивы в файлах", "archives in files", false),
    ("udisksctl", "флешки и диски", "USB drives", false),
    ("git", "обновления", "updates", false),
    ("wlsunset", "ночной свет", "night light", false),
    ("tesseract", "текст со скриншота", "text from screenshots", false),
    ("zbarimg", "QR-коды со скриншота", "QR codes from screenshots", false),
    ("cargo", "сборка обновлений", "building updates", false),
    ("ssh-keygen", "проверка подписи выпусков", "release signature check", false),
];

pub fn which(c: &str) -> bool {
    // pictures (NERI_FROZEN_NOW) must not depend on the programs installed on the machine they are made on
    if std::env::var_os("NERI_FROZEN_NOW").is_some() {
        return false;
    }
    neri_px::paths::find_exe(c).is_some()
}

/// сам шелл: neri-shell (или neri) без команды либо с `run`; `neri update apply` и прочие команды
/// CLI — тоже процессы neri-shell, их за шелл не считаем
pub(crate) fn shell_pids() -> Vec<u32> {
    let Ok(rd) = std::fs::read_dir("/proc") else { return vec![] };
    rd.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| {
            let c = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
            let parts: Vec<String> = c.split(|b| *b == 0).filter(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).to_string()).collect();
            let exe = parts.first().map(|f| f.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_default();
            (exe == "neri-shell" || exe == "neri") && (parts.len() == 1 || (parts.len() == 2 && parts[1] == "run"))
        })
        .collect()
}

pub(crate) fn pss_mb(pid: u32) -> f32 {
    std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok().and_then(|t| crate::sys::kv_num(&t, "Pss:")).map(|k| k as f32 / 1024.0).unwrap_or(0.0)
}

/// кто держит имя на шине: имя процесса или None
fn owner(c: &zbus::blocking::Connection, name: &str) -> Option<String> {
    let p = zbus::blocking::fdo::DBusProxy::new(c).ok()?;
    let n = zbus::names::BusName::try_from(name).ok()?;
    let o = p.get_name_owner(n.clone()).ok()?;
    let pid = p.get_connection_unix_process_id(zbus::names::BusName::from(o)).ok();
    // имя программы: comm обрезан до 15 знаков («xdg-desktop-por»), тогда — из пути (свои
    // процессы) или из argv[0], если comm — его начало (у системных exe не прочитать)
    let prog = |pid: u32| {
        let base = |s: &str| std::path::Path::new(s).file_name().map(|n| n.to_string_lossy().to_string());
        let comm = std::fs::read_to_string(format!("/proc/{pid}/comm")).ok().map(|s| s.trim().to_string())?;
        if comm.len() < 15 {
            return Some(comm);
        }
        let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p| base(&p.to_string_lossy()));
        let arg0 = std::fs::read(format!("/proc/{pid}/cmdline")).ok().and_then(|c| c.split(|b| *b == 0).next().and_then(|a| base(&String::from_utf8_lossy(a))));
        exe.or(arg0).filter(|n| n.starts_with(&comm)).or(Some(comm))
    };
    Some(pid.and_then(prog).unwrap_or_else(|| "?".into()))
}
fn activatable(c: &zbus::blocking::Connection, name: &str) -> bool {
    zbus::blocking::fdo::DBusProxy::new(c).ok().and_then(|p| p.list_activatable_names().ok()).map(|l| l.iter().any(|n| n.as_str() == name)).unwrap_or(false)
}

// ── the same rows, as data: `neri doctor --json` (the monitor reads it). One code path: the rows of every check go through `line` and
// `sec`, which print them or, when a collector is set, keep them. The text and the JSON can therefore never disagree.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// ok | note | warn | bad
    pub status: &'static str,
    pub name: String,
    pub detail: String,
    /// the command that fixes it, when the check knows one
    pub fix: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sec {
    pub title: String,
    pub rows: Vec<Row>,
}

thread_local! {
    static COLLECT: std::cell::RefCell<Option<Vec<Sec>>> = const { std::cell::RefCell::new(None) };
}

fn collecting() -> bool {
    COLLECT.with(|c| c.borrow().is_some())
}

/// the colours and the mark of a styled mark string, as a status word
pub fn status_of(mark: &str) -> &'static str {
    if mark.contains('✓') {
        "ok"
    } else if mark.contains('✕') {
        "bad"
    } else if mark.contains('!') {
        "warn"
    } else {
        "note"
    }
}

fn plain(s: &str) -> String {
    // remove terminal colour sequences (ESC [ … m)
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            for d in it.by_ref() {
                if d == 'm' {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// K-36: sleep is switched off on this system (the targets are masked) while the lid or the suspend key still ask for it: logind then retries
/// the refused suspend hundreds of thousands of times, burning the CPU, until the battery is empty (found in the journal of 2026-12-20: 269,268
/// lines in 8 minutes, then a forced power-off)
pub(crate) fn sleep_trap(masked: bool, lid: &str, suspend_key: &str) -> bool {
    masked && (lid == "suspend" || lid == "hibernate" || suspend_key == "suspend")
}

fn logind_prop(name: &str) -> String {
    let o = std::process::Command::new("busctl").args(["get-property", "org.freedesktop.login1", "/org/freedesktop/login1", "org.freedesktop.login1.Manager", name]).output();
    o.ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_start_matches("s ").trim_matches('"').to_string()).unwrap_or_default()
}

fn sleep_check(y: &Sty, problems: &mut u32) {
    // pictures (NERI_FROZEN_NOW) do not depend on the machine they are made on
    if std::env::var_os("NERI_FROZEN_NOW").is_some() || !which("systemctl") {
        return;
    }
    let state = std::process::Command::new("systemctl").args(["is-enabled", "suspend.target"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let masked = state == "masked";
    let (lid, key) = (logind_prop("HandleLidSwitch"), logind_prop("HandleSuspendKey"));
    sec(y, &crate::tf!("сон и крышка", "sleep and the lid", "suspensão e tampa"));
    if sleep_trap(masked, &lid, &key) {
        *problems += 1;
        line(y, &y.bad("✕"), "suspend.target", &crate::tf!("сон выключен (masked), а крышка просит сон: система без конца повторяет отказ и разряжает батарею", "sleep is switched off (masked) but the lid asks for it: the system retries the refusal endlessly and drains the battery", "a suspensão está desligada (masked), mas a tampa a pede: o sistema repete a recusa sem parar e esgota a bateria"));
        fix(y, &crate::tf!("включить сон: sudo systemctl unmask sleep.target suspend.target hibernate.target hybrid-sleep.target", "allow sleep: sudo systemctl unmask sleep.target suspend.target hibernate.target hybrid-sleep.target", "permitir suspensão: sudo systemctl unmask sleep.target suspend.target hibernate.target hybrid-sleep.target"));
        fix(y, &crate::tf!("или крышка только блокирует: printf '[Login]\\nHandleLidSwitch=lock\\nHandleSuspendKey=ignore\\n' | sudo tee /etc/systemd/logind.conf.d/neri-no-sleep.conf; sudo systemctl kill -s HUP systemd-logind", "or the lid only locks: printf '[Login]\\nHandleLidSwitch=lock\\nHandleSuspendKey=ignore\\n' | sudo tee /etc/systemd/logind.conf.d/neri-no-sleep.conf; sudo systemctl kill -s HUP systemd-logind", "ou a tampa só bloqueia: printf '[Login]\\nHandleLidSwitch=lock\\nHandleSuspendKey=ignore\\n' | sudo tee /etc/systemd/logind.conf.d/neri-no-sleep.conf; sudo systemctl kill -s HUP systemd-logind"));
    } else if masked {
        line(y, &y.warn("·"), "suspend.target", &crate::tf!("сон выключен (masked); крышка не просит сон", "sleep is switched off (masked); the lid does not ask for it", "a suspensão está desligada (masked); a tampa não a pede"));
    } else {
        line(y, &y.ok("✓"), "suspend.target", &crate::tf!("сон разрешён", "sleep is allowed", "a suspensão é permitida"));
    }
}

fn sec(y: &Sty, name: &str) {
    if collecting() {
        COLLECT.with(|c| c.borrow_mut().as_mut().unwrap().push(Sec { title: name.to_string(), rows: vec![] }));
    } else {
        y.section(name);
    }
}

fn line(y: &Sty, mark: &str, what: &str, note: &str) {
    if collecting() {
        COLLECT.with(|c| {
            let mut b = c.borrow_mut();
            let v = b.as_mut().unwrap();
            if v.is_empty() {
                v.push(Sec { title: String::new(), rows: vec![] });
            }
            v.last_mut().unwrap().rows.push(Row { status: status_of(mark), name: what.to_string(), detail: plain(note), fix: String::new() });
        });
        return;
    }
    // длинное имя не налезает на пояснение: хотя бы два пробела (найдено в ВМ: «config.kdlvalidates»)
    let pad = 22usize.saturating_sub(what.chars().count()).max(2);
    println!("   {mark} {}{}{}", what, " ".repeat(pad), y.dim(note));
}

/// the command that fixes the row above (bold in the text, a field in the data)
fn fix(y: &Sty, text: &str) {
    if collecting() {
        COLLECT.with(|c| {
            if let Some(r) = c.borrow_mut().as_mut().and_then(|v| v.last_mut()).and_then(|s| s.rows.last_mut()) {
                r.fix = plain(text);
            }
        });
    } else {
        println!("   {}", y.bold(text));
    }
}

/// the whole check as data
pub fn gather_rows(y: &Sty) -> (Vec<Sec>, u32) {
    COLLECT.with(|c| *c.borrow_mut() = Some(vec![]));
    let mut problems = 0;
    gather(y, &mut problems);
    let v = COLLECT.with(|c| c.borrow_mut().take()).unwrap_or_default();
    (v.into_iter().filter(|s| !s.rows.is_empty()).collect(), problems)
}

/// the JSON of `neri doctor --json` (schema 1)
pub fn to_json(sections: &[Sec], problems: u32, at: u64, lang: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": 1,
        "at": at,
        "lang": lang,
        "problems": problems,
        "sections": sections.iter().map(|s| serde_json::json!({
            "title": s.title,
            "rows": s.rows.iter().map(|r| serde_json::json!({ "status": r.status, "name": r.name, "detail": r.detail, "fix": r.fix })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

pub fn run_json(y: &Sty) -> i32 {
    let (secs, problems) = gather_rows(y);
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    println!("{}", serde_json::to_string_pretty(&to_json(&secs, problems, at, crate::i18n::code())).unwrap_or_default());
    i32::from(problems > 0)
}

/// экран входа: neri-greet стоит, greetd — менеджер входа, вид шелла до него доходит, как прошёл
/// последний запуск (greet-session пишет его в /var/lib/neri-greet/log)
fn login(y: &Sty) {
    let greet = crate::login::installed();
    if !greet && !std::path::Path::new("/usr/share/sddm/themes/neri").exists() {
        return;
    }
    sec(y, &crate::tf!("экран входа", "login screen", "tela de login"));
    if !greet {
        line(y, &y.warn("·"), "SDDM", &crate::tf!("тема Neri до 2.6; свой экран входа: neri setup", "the Neri theme of before 2.6; our own login screen: neri setup", "o tema Neri de antes da 2.6; nossa própria tela de login: neri setup"));
        return;
    }
    line(y, &y.ok("✓"), "neri-greet", &crate::login::greet_bin().map(|p| p.display().to_string()).unwrap_or_default());
    match crate::login::dm() {
        Some(false) => line(y, &y.warn("·"), "greetd", &crate::tf!("не менеджер входа: neri setup", "not the login manager: neri setup", "não é o gerenciador de login: neri setup")),
        _ => line(y, &y.ok("✓"), "greetd", &crate::tf!("менеджер входа", "the login manager", "o gerenciador de login")),
    }
    if crate::login::writable() {
        line(y, &y.ok("✓"), &crate::tf!("вид", "look", "visual"), &crate::login::dir().display().to_string());
    } else {
        line(y, &y.warn("·"), &crate::tf!("вид", "look", "visual"), &crate::tf!("папка не твоя: экран входа не идёт за шеллом", "the folder is not yours: the login screen does not follow the shell", "a pasta não é sua: a tela de login não acompanha o shell"));
    }
    let last = crate::login::last_result();
    if !last.is_empty() {
        let bad = last.split(' ').nth(2).is_some_and(|w| w == "fail" || w == "text");
        let mark = if bad { y.warn("·") } else { y.ok("✓") };
        line(y, &mark, &crate::tf!("последний запуск", "last start", "última inicialização"), &format!("{last} · neri login log"));
    }
    if let Some(cmd) = sddm_unused(&last) {
        line(y, &y.warn("·"), "SDDM", &crate::tf!("стоит, но не нужен: убери, если им не пользуется KDE или другой стол", "installed but unused: remove it unless KDE or another desktop uses it", "instalado, mas sem uso: remova se o KDE ou outra área de trabalho não o usar"));
        fix(y, &cmd);
    }
}

/// SDDM остался после перехода на greetd (до 2.6 его ставил сам установщик): пакет есть, службы нет.
/// Команда удаления — только когда greetd уже менеджер входа и новый экран входа хоть раз впустил
/// (последний запуск «ok»): чужой стол (KDE) решает сам, удалять ли, поэтому только подсказка
fn sddm_unused(last: &str) -> Option<String> {
    let ok = last.split(' ').nth(2) == Some("ok");
    if !ok || crate::login::dm() != Some(true) || !which("sddm") {
        return None;
    }
    let su = if which("sudo") || !which("doas") { "sudo" } else { "doas" };
    let rm = [
        ("pacman", "pacman -Rns sddm"),
        ("dnf", "dnf remove sddm"),
        ("apt-get", "apt autoremove --purge sddm"),
        ("zypper", "zypper remove --clean-deps sddm"),
        ("xbps-remove", "xbps-remove -R sddm"),
        ("apk", "apk del sddm"),
        ("emerge", "emerge --depclean x11-misc/sddm"),
    ];
    rm.iter().find(|(pm, _)| which(pm)).map(|(_, c)| format!("{su} {c}"))
}

/// службы D-Bus: (имя, для чего RU, EN); ours — должен держать шелл (если служба включена)
fn services(y: &Sty, problems: &mut u32) {
    let set = crate::config::Settings::load();
    sec(y, &crate::tf!("службы", "services", "serviços"));
    if let Ok(c) = zbus::blocking::Connection::session() {
        for (name, ru, en, want) in [
            ("org.freedesktop.Notifications", "уведомления", "notifications", set.agent_notif.then_some("neri-shell")),
            ("org.kde.StatusNotifierWatcher", "трей", "tray", set.agent_tray.then_some("neri-shell")),
            ("org.freedesktop.portal.Desktop", "порталы", "portals", None),
        ] {
            let label = crate::i18n::select(ru, en);
            match owner(&c, name) {
                Some(who) if want.map(|w| w == who).unwrap_or(true) => line(y, &y.ok("✓"), label, &who),
                Some(who) => line(y, &y.warn("!"), label, &crate::tf!("держит {}, а не шелл", "owned by {}, not the shell", "controlado por {}, não pelo shell", who)),
                None if want.is_none() && activatable(&c, name) => line(y, &y.ok("✓"), label, &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
                // шелла нет в этом сеансе (ssh, консоль): это не поломка, а другой сеанс
                None if want.is_some() && !shell_pids().iter().any(|p| *p != std::process::id()) => {
                    line(y, &y.dim("·"), label, &crate::tf!("шелл не запущен в этом сеансе", "the shell is not running in this session", "o shell não está rodando nesta sessão"));
                }
                None => {
                    *problems += 1;
                    line(y, &y.bad("✕"), label, &crate::tf!("никто не держит {}", "nobody owns {}", "ninguém controla {}", name));
                }
            }
        }
        let yp = "org.freedesktop.impl.portal.desktop.neri";
        let run = !pids("neri-files", "--portal").is_empty();
        if run || activatable(&c, yp) {
            line(y, &y.ok("✓"), &crate::tf!("портал neri-files", "neri-files portal", "portal neri-files"), &if run { crate::tf!("работает", "running", "em execução") } else { crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda") });
        } else if !crate::proc::have("neri-files") {
            // neri-files не выбран при установке: диалоги выбора файлов — от GTK или KDE
            line(y, &y.dim("·"), &crate::tf!("портал neri-files", "neri-files portal", "portal neri-files"), &crate::tf!("neri-files не установлен: диалоги — от GTK/KDE", "neri-files not installed: dialogs come from GTK/KDE", "neri-files não instalado: diálogos do GTK/KDE"));
        } else {
            *problems += 1;
            line(y, &y.bad("✕"), &crate::tf!("портал neri-files", "neri-files portal", "portal neri-files"), &crate::tf!("не установлен: install.sh (шаг «файлы»)", "not installed: install.sh (the «files» step)", "não instalado: install.sh (etapa «arquivos»)"));
        }
    } else {
        *problems += 1;
        line(y, &y.bad("✕"), &crate::tf!("сессионная шина", "session bus", "barramento de sessão"), &crate::tf!("нет", "missing", "ausente"));
    }
    if let Some(c) = crate::net::system() {
        for (name, ru, en) in [
            ("org.freedesktop.PolicyKit1", "polkit", "polkit"),
            ("org.freedesktop.NetworkManager", "сеть", "network"),
            ("net.hadess.PowerProfiles", "профили питания", "power profiles"),
            ("org.bluez", "bluetooth", "bluetooth"),
        ] {
            let label = crate::i18n::select(ru, en);
            match owner(&c, name) {
                Some(who) => line(y, &y.ok("✓"), label, &who),
                None if activatable(&c, name) => line(y, &y.ok("✓"), label, &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
                None => line(y, &y.dim("·"), label, &crate::tf!("нет (то, что от неё, в баре скрыто)", "absent (what needs it is hidden)", "ausente (as funções que dependem dele ficam ocultas)")),
            }
        }
    }
    sound_server_row(y);
    if !which("neri-agents") {
        line(y, &y.dim("·"), "neri-agents", &crate::tf!("нет: окон пароля polkit и автоподключения нет — это часть шелла, вернёт ./install.sh", "missing: no polkit password window and no automount; it is part of the shell, ./install.sh brings it back", "ausente: sem janela de senha do polkit e sem montagem automática; faz parte do shell, o ./install.sh traz de volta"));
    }
}

/// which sound server answers, from the text of `pactl info` (the supported stack is PipeWire; PulseAudio works but is the older way)
pub(crate) fn sound_server(info: &str) -> &'static str {
    let name = info.lines().find_map(|l| l.strip_prefix("Server Name:")).unwrap_or("").to_ascii_lowercase();
    if name.contains("pipewire") {
        "pipewire"
    } else if name.contains("pulseaudio") {
        "pulseaudio"
    } else {
        "none"
    }
}

fn sound_server_row(y: &Sty) {
    // pictures (NERI_FROZEN_NOW) do not depend on the machine they are made on
    if std::env::var_os("NERI_FROZEN_NOW").is_some() || !which("pactl") {
        return;
    }
    let out = std::process::Command::new("pactl").arg("info").env("LC_ALL", "C").output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let label = &crate::tf!("звуковой сервер", "sound server", "servidor de som");
    match sound_server(&out) {
        "pipewire" => line(y, &y.ok("✓"), label, "PipeWire"),
        "pulseaudio" => line(y, &y.warn("·"), label, &crate::tf!("PulseAudio: работает, но поддерживается PipeWire", "PulseAudio: it works, but PipeWire is the supported one", "PulseAudio: funciona, mas o PipeWire é o suportado")),
        _ => line(y, &y.dim("·"), label, &crate::tf!("не отвечает: страница звука будет пустой", "does not answer: the sound page will be empty", "não responde: a página de som ficará vazia")),
    }
}

/// путь программы из PATH
fn path_of(c: &str) -> Option<std::path::PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(c)).find(|p| p.is_file())
}

/// собственные части Neri: команда `neri`, fish для kitty, место по часовому поясу, файл экрана входа.
/// Только предупреждения: ничего из этого не мешает работать, но подсказывает, что не договорено
fn neri_parts(y: &Sty) {
    sec(y, "Neri");
    // команда neri: наша ссылка, чужая программа с тем же именем (файловый менеджер Cinnamon) или нет вовсе
    let me = std::fs::canonicalize(neri_px::paths::self_exe()).ok();
    match path_of("neri") {
        Some(p) if std::fs::canonicalize(&p).ok() == me => line(y, &y.ok("✓"), "neri", &crate::tf!("команда: {}", "the command: {}", "o comando: {}", p.display())),
        Some(p) => line(y, &y.warn("·"), "neri", &crate::tf!("это другая программа ({}): команда шелла — neri", "another program owns the name ({}): the shell's command is neri", "outro programa usa o nome ({}): o comando do shell é neri", p.display())),
        None => line(y, &y.warn("·"), "neri", &crate::tf!("нет ссылки: ln -s neri-shell ~/.local/bin/neri", "no link: ln -s neri-shell ~/.local/bin/neri", "sem link: ln -s neri-shell ~/.local/bin/neri")),
    }
    // fish: kitty запускает его ради подсказок, если он стоит и включён
    let conf = std::fs::read_to_string(crate::config::config_dir().join("kitty/neri-shell.conf")).unwrap_or_default();
    if !which("fish") {
        line(y, &y.dim("·"), "fish", &crate::tf!("нет: подсказок команд в kitty не будет", "missing: no command suggestions in kitty", "ausente: sem sugestões de comandos no kitty"));
    } else if conf.lines().any(|l| l.trim() == "shell fish") {
        line(y, &y.ok("✓"), "fish", &crate::tf!("kitty запускает fish", "kitty starts fish", "o kitty abre o fish"));
    } else {
        line(y, &y.warn("·"), "fish", &crate::tf!("стоит, но kitty его не запускает (терминал → подсказки как в fish)", "installed, but kitty does not start it (settings → fonts → terminal)", "instalado, mas o kitty não o abre (configurações → fontes → terminal)"));
    }
    // место: часовой пояс называет город
    match (crate::locate::tz_id(), crate::locate::cached()) {
        (Some(tz), Some((la, lo, name))) => line(y, &y.ok("✓"), &crate::tf!("место", "place", "lugar"), &format!("{tz} → {name} ({la:.2}, {lo:.2})")),
        (Some(tz), None) => line(y, &y.dim("·"), &crate::tf!("место", "place", "lugar"), &crate::tf!("{}: город ещё не определён (нужен погодный виджет или ночной свет в режиме auto)", "{}: no city resolved yet (the weather widget or night light on auto asks)", "{}: cidade ainda não resolvida (o widget de clima ou a luz noturna em auto pergunta)", tz)),
        (None, _) => line(y, &y.dim("·"), &crate::tf!("место", "place", "lugar"), &crate::tf!("часовой пояс системы не называет город", "the system time zone names no city", "o fuso horário do sistema não indica uma cidade")),
    }
    // экран входа: файл вида должен нести часы и ночной свет
    if crate::login::installed() {
        let look = std::fs::read_to_string(crate::login::dir().join("look.json")).unwrap_or_default();
        if look.contains("\"clock12\"") && look.contains("\"nightOn\"") {
            line(y, &y.ok("✓"), &crate::tf!("экран входа", "login screen", "tela de login"), &crate::tf!("часы и ночной свет — как на столе", "clock and night light follow the desktop", "relógio e luz noturna seguem a área de trabalho"));
        } else {
            line(y, &y.warn("·"), &crate::tf!("экран входа", "login screen", "tela de login"), &crate::tf!("файл вида без часов и ночного света: neri login sync (и свежий экран входа)", "its look file lacks the clock and night light: neri login sync (and a current login screen)", "o arquivo de aparência não tem relógio nem luz noturna: neri login sync (e uma tela de login atual)"));
        }
    }
}

// ── handlers: what opens things and starts the session points at programs that exist (K-32: a double-click on a .exe did nothing for days:
// the default was a Nemo-era entry whose program is gone; K-31: the login session could still be ended by a Ctrl+C) ──

/// the program a launcher entry starts: the first word of its Exec line, without field codes
pub fn exec_program(desktop: &str) -> Option<String> {
    let l = desktop.lines().find_map(|l| l.strip_prefix("Exec="))?;
    let first = l.split_whitespace().next()?;
    (!first.starts_with('%')).then(|| first.trim_matches('"').to_string())
}

#[derive(Debug, PartialEq)]
pub enum Handler {
    /// nothing is the default
    Unset,
    /// the default names an entry that cannot be found
    NoEntry(String),
    /// the entry starts a program that is not there
    Dead(String, String),
    Ok(String),
}

/// judge a default handler: its entry text (None: no such file) and whether a program exists
pub fn judge_handler(default: &str, entry: Option<&str>, have: &dyn Fn(&str) -> bool) -> Handler {
    let d = default.trim();
    if d.is_empty() {
        return Handler::Unset;
    }
    let Some(text) = entry else { return Handler::NoEntry(d.to_string()) };
    match exec_program(text) {
        Some(p) if have(&p) => Handler::Ok(p),
        Some(p) => Handler::Dead(d.to_string(), p),
        None => Handler::NoEntry(d.to_string()),
    }
}

fn desktop_text(name: &str) -> Option<String> {
    let home = neri_px::paths::home();
    [home.join(".local/share/applications"), "/usr/local/share/applications".into(), "/usr/share/applications".into()].iter().find_map(|d| std::fs::read_to_string(d.join(name)).ok())
}

fn default_for(mime: &str) -> String {
    std::process::Command::new("xdg-mime").args(["query", "default", mime]).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// does this greeter binary start the session through the Ctrl+C-proof wrapper? (the wrapper's name is in it)
pub fn greeter_knows_wrapper(binary: &[u8]) -> bool {
    binary.windows(b"neri-session".len()).any(|w| w == b"neri-session")
}

fn handlers(y: &Sty, problems: &mut u32) {
    sec(y, &crate::tf!("чем что открывается", "what opens what", "o que abre o quê"));
    let have = |p: &str| which(p);
    // Windows programs
    if which("neri-game") {
        let cur = default_for("application/x-ms-dos-executable");
        let entry = desktop_text(&cur);
        let name = crate::tf!(".exe — Windows-программы", ".exe: Windows programs", ".exe: programas do Windows");
        match judge_handler(&cur, entry.as_deref(), &have) {
            Handler::Ok(p) => line(y, &y.ok("✓"), &name, &format!("{cur} → {p}")),
            Handler::Unset => {
                line(y, &y.warn("·"), &name, &crate::tf!("ничем не открываются", "nothing opens them", "nada os abre"));
                fix(y, "neri-game register");
            }
            Handler::NoEntry(d) => {
                *problems += 1;
                line(y, &y.bad("✕"), &name, &crate::tf!("{} — такой записи нет", "{}: there is no such entry", "{}: essa entrada não existe", d));
                fix(y, "neri-game register");
            }
            Handler::Dead(d, p) => {
                *problems += 1;
                line(y, &y.bad("✕"), &name, &crate::tf!("{} запускает {}, а его нет", "{} starts {}, which is not there", "{} inicia {}, que não existe", d, p));
                fix(y, "neri-game register");
            }
        }
    }
    // file dialogs of other programs
    if which("neri-files") {
        let portals = neri_px::paths::config_dir().join("xdg-desktop-portal/niri-portals.conf");
        let name = crate::tf!("окна файлов", "file windows", "janelas de arquivos");
        match std::fs::read_to_string(&portals) {
            Ok(t) if t.starts_with("# neri:") && t.contains("FileChooser=neri;") => line(y, &y.ok("✓"), &name, "neri-files"),
            Ok(t) if crate::agents::is_ours(&t) => {
                *problems += 1;
                line(y, &y.bad("✕"), &name, &crate::tf!("файл порталов старый или не указывает на neri-files", "the portal file is old or does not point at neri-files", "o arquivo de portais é antigo ou não aponta para o neri-files"));
                fix(y, "neri-shell config portals");
            }
            Ok(_) => line(y, &y.dim("·"), &name, &crate::tf!("свой файл порталов — не трогаем", "your own portal file: left alone", "seu próprio arquivo de portais: deixado como está")),
            Err(_) => line(y, &y.dim("·"), &name, &crate::tf!("порталы — как их отдаёт niri", "portals as niri ships them", "portais como o niri os entrega")),
        }
    }
    // the login session: a Ctrl+C on the login terminal must not end the desktop
    let greeter = std::path::Path::new("/usr/local/bin/neri-greet");
    if greeter.exists() {
        let name = crate::tf!("вход: Ctrl+C не завершает сеанс", "login: Ctrl+C does not end the session", "login: Ctrl+C não encerra a sessão");
        let knows = std::fs::read(greeter).map(|b| greeter_knows_wrapper(&b)).unwrap_or(false);
        let wrapper = std::path::Path::new("/usr/local/lib/neri/neri-session").is_file();
        if knows && wrapper {
            line(y, &y.ok("✓"), &name, "neri-session");
        } else {
            *problems += 1;
            line(y, &y.bad("✕"), &name, &crate::tf!("экран входа старый: Ctrl+C на нём может закрыть сеанс", "the login screen is old: a Ctrl+C on it can end the session", "a tela de login é antiga: um Ctrl+C nela pode encerrar a sessão"));
            fix(y, "tools/install-session-wrapper.sh");
        }
    }
}

/// every check, in order, into `problems` (the count); printed or collected, see `line`
fn gather(y: &Sty, problems: &mut u32) {
    sec(y, &crate::tf!("программы", "programs", "programas"));
    for (c, ru, en, req) in DEPS {
        let what = crate::i18n::select(ru, en);
        if which(c) {
            line(y, &y.ok("✓"), c, what);
        } else if *req {
            *problems += 1;
            line(y, &y.bad("✕"), c, &crate::tf!("нужен: {}", "required: {}", "necessário: {}", what));
        } else {
            line(y, &y.warn("·"), c, &crate::tf!("нет — не будет: {}", "missing, no {}", "ausente, sem {}", what));
        }
    }
    services(y, problems);
    neri_parts(y);
    handlers(y, problems);
    // новым функциям не хватает пакетов (установщик записал, обновление без sudo не поставило)
    if let Some(n) = crate::need::load() {
        sec(y, &crate::tf!("не поставлено из выбранного при установке", "not installed of what the install chose", "não instalado do que a instalação escolheu"));
        line(y, &y.warn("·"), &n.what(), "");
        fix(y, &n.line());
    }
    sec(y, &crate::tf!("настройки", "config", "configuração"));
    let (bad, unknown) = crate::config::Settings::problems(&crate::cli::file_json());
    if bad.is_empty() && unknown.is_empty() {
        line(y, &y.ok("✓"), "shell.json", &crate::config::settings_path().display().to_string());
    }
    for k in &bad {
        *problems += 1;
        line(y, &y.bad("✕"), k, &crate::tf!("негодное значение, взято по умолчанию", "bad value, default used", "valor inválido; usando o padrão"));
    }
    for k in &unknown {
        line(y, &y.warn("·"), k, &crate::tf!("неизвестный ключ, пропущен", "unknown key, ignored", "chave desconhecida, ignorada"));
    }
    if which("niri") {
        let cfg = crate::niricfg::config_path();
        let name = neri_px::paths::pretty(&cfg);
        let ok = std::process::Command::new("niri").arg("validate").arg("-c").arg(&cfg).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if ok {
            line(y, &y.ok("✓"), &name, &crate::tf!("проходит проверку", "validates", "válido"));
        } else {
            *problems += 1;
            line(y, &y.bad("✕"), &name, &crate::tf!("не проходит: niri validate", "fails: niri validate", "falhou: niri validate"));
        }
        // клавиши, правила и вид neri приходят в niri одной строкой include
        if crate::niricfg::status().connected {
            line(y, &y.ok("✓"), "neri ↔ niri", &crate::tf!("часть neri подключена", "neri's part is connected", "a parte do neri está conectada"));
        } else {
            *problems += 1;
            line(y, &y.warn("·"), "neri ↔ niri", &crate::tf!("не подключён: neri niri connect (клавиш шелла пока нет)", "not connected: neri niri connect (the shell's keys are missing)", "não conectado: neri niri connect (faltam os atalhos do shell)"));
        }
    }
    login(y);
    sleep_check(y, problems);
    // слабая или виртуальная машина: эффекты съедают её, лёгкий режим их снимает
    if let Some(why) = crate::lite::reason() {
        let set = crate::config::Settings::load();
        sec(y, &crate::tf!("машина", "machine", "máquina"));
        let note = if set.lite { crate::tf!("лёгкий режим включён", "lite mode is on", "o modo leve está ativado") } else { crate::tf!("включи лёгкий режим: neri config set lite true (настройки → вид)", "turn on lite mode: neri config set lite true (settings → look)", "ative o modo leve: neri config set lite true (configurações → visual)") };
        line(y, &if set.lite { y.ok("✓") } else { y.warn("·") }, &why, &note);
    }
    // кеш сборки лежит на диске, пока его не уберут: не проблема, но гигабайты стоит показать
    let cache = crate::clean::total();
    if cache >= 100 << 20 {
        sec(y, &crate::tf!("диск", "disk", "disco"));
        line(y, &y.dim("·"), &crate::tf!("кеш сборки", "build cache", "cache de compilação"), &crate::tf!("{} — neri clean убирает (нужен только следующей сборке)", "{}: neri clean removes it (only the next build needs it)", "{}: neri clean remove (necessário apenas na próxima compilação)", crate::clean::human(cache)));
    }
    snapshots(y);
}

pub fn run(y: &Sty) -> i32 {
    let mut problems = 0u32;
    gather(y, &mut problems);
    println!("   {}", y.dim(&crate::tf!("игры: neri doctor games", "games: neri doctor games", "jogos: neri doctor games")));
    println!();
    if problems == 0 {
        println!(" {} {}\n", y.ok("✓"), crate::tf!("всё в порядке", "all good", "tudo certo"));
        0
    } else {
        println!(" {} {}\n", y.warn("!"), crate::tf!("проблем: {}", "problems: {}", "problemas: {}", problems));
        1
    }
}

pub fn status(y: &Sty) {
    sec(y, &crate::tf!("работает", "running", "em execução"));
    match shell_pids().into_iter().find(|p| *p != std::process::id()) {
        Some(pid) => line(y, &y.ok("✓"), "neri-shell", &crate::tf!("pid {}, {:.1} МБ", "pid {}, {:.1} MB", "pid {}, {:.1} MB", pid, pss_mb(pid))),
        None => line(y, &y.bad("✕"), "neri-shell", &crate::tf!("не запущен", "not running", "fora de execução")),
    }
    match pids("neri-files", "--portal").first() {
        Some(pid) => line(y, &y.ok("✓"), &crate::tf!("портал файлов", "file portal", "portal de arquivos"), &crate::tf!("pid {}, {:.1} МБ", "pid {}, {:.1} MB", "pid {}, {:.1} MB", pid, pss_mb(*pid))),
        None => line(y, &y.dim("·"), &crate::tf!("портал файлов", "file portal", "portal de arquivos"), &crate::tf!("запустится по запросу", "starts on demand", "inicia sob demanda")),
    }
    let lvl = crate::niri::fork_level();
    let nv = std::process::Command::new("niri").arg("--version").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if std::env::var_os("NIRI_SOCKET").is_some() {
        line(y, &y.ok("✓"), "niri", &if lvl > 0 { crate::tf!("{} (neri-niri, уровень {})", "{} (neri-niri, level {})", "{} (neri-niri, nível {})", nv, lvl) } else { nv });
    } else {
        line(y, &y.dim("·"), "niri", &crate::tf!("не в сеансе niri", "not in a niri session", "fora de uma sessão niri"));
    }
    if crate::niri::game_focused() {
        line(y, &y.acc("▪"), &crate::tf!("игра", "game", "jogo"), &crate::tf!("в фокусе — шелл не перезапускается", "has focus: the shell will not restart", "está em foco: o shell não será reiniciado"));
    }
    let u = crate::update::installed();
    let last = crate::update::last();
    let upd = match last {
        Some(i) if !i.err.is_empty() => y.warn(&i.err),
        Some(i) if i.available => y.acc(&crate::tf!("доступно {} (neri update)", "{} available (neri update)", "{} disponível (neri update)", i.latest)),
        Some(i) if i.reference.is_empty() => crate::tf!("выпусков ещё нет", "no releases yet", "ainda sem versões publicadas"),
        Some(_) => crate::tf!("свежее", "up to date", "atualizado"),
        None => crate::tf!("не проверялось", "never checked", "nunca verificado"),
    };
    line(y, &y.ok("✓"), &crate::tf!("версия", "version", "versão"), &format!("{}  ·  {upd}", if u.version.is_empty() { env!("CARGO_PKG_VERSION") } else { &u.version }));
}

/// снимки системы: neri сам откатывает только свои бинари (neri update rollback); всю систему
/// откатывают снимки btrfs (snapper, timeshift) или zfs — показать, есть ли они и как сделать
fn snapshots(y: &Sty) {
    let fs = std::process::Command::new("findmnt").args(["-no", "FSTYPE", "/"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if fs != "btrfs" && fs != "zfs" {
        return;
    }
    sec(y, &crate::tf!("снимки системы", "system snapshots", "instantâneos do sistema"));
    let tool = ["snapper", "timeshift", "zfs"].into_iter().find(|t| which(t));
    let (mark, note) = match tool {
        Some("snapper") => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo snapper create -d 'before neri update'", "before a big update: sudo snapper create -d 'before neri update'", "antes de uma atualização grande: sudo snapper create -d 'before neri update'")),
        Some("timeshift") => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo timeshift --create --comments 'before neri update'", "before a big update: sudo timeshift --create --comments 'before neri update'", "antes de uma atualização grande: sudo timeshift --create --comments 'before neri update'")),
        Some(_) => (y.ok("✓"), crate::tf!("перед большим обновлением: sudo zfs snapshot <пул>/ROOT@neri", "before a big update: sudo zfs snapshot <pool>/ROOT@neri", "antes de uma atualização grande: sudo zfs snapshot <pool>/ROOT@neri")),
        None => (y.dim("·"), crate::tf!("корень на {}, но нет snapper или timeshift: систему откатить нечем", "the root is {} but there is no snapper or timeshift: nothing rolls the system back", "a raiz é {}, mas não há snapper nem timeshift: não é possível reverter o sistema", fs)),
    };
    line(y, &mark, &fs, &note);
}

#[cfg(test)]
mod json_tests {
    use super::*;

    #[test]
    fn marks_become_status_words_with_or_without_colour() {
        assert_eq!(status_of("✓"), "ok");
        assert_eq!(status_of("\u{1b}[32m✓\u{1b}[0m"), "ok");
        assert_eq!(status_of("✕"), "bad");
        assert_eq!(status_of("!"), "warn");
        assert_eq!(status_of("·"), "note");
        assert_eq!(plain("\u{1b}[1mneri update need --run\u{1b}[0m"), "neri update need --run");
    }

    #[test]
    fn the_json_of_doctor_is_schema_1_and_keeps_every_row() {
        let secs = vec![Sec { title: "programs".into(), rows: vec![Row { status: "ok", name: "niri".into(), detail: "the compositor".into(), fix: String::new() }, Row { status: "bad", name: "setsid".into(), detail: "required".into(), fix: "sudo dnf install util-linux".into() }] }];
        let j = to_json(&secs, 1, 1234, "en");
        assert_eq!((j["schema"].as_u64(), j["at"].as_u64(), j["lang"].as_str(), j["problems"].as_u64()), (Some(1), Some(1234), Some("en"), Some(1)));
        assert_eq!(j["sections"][0]["title"], "programs");
        assert_eq!(j["sections"][0]["rows"][1]["fix"], "sudo dnf install util-linux");
        assert_eq!(j["sections"][0]["rows"][0]["status"], "ok");
    }

    #[test]
    fn rows_and_fixes_collect_in_order_and_a_fix_belongs_to_the_row_above() {
        let y = Sty::new(&crate::config::Settings::default());
        COLLECT.with(|c| *c.borrow_mut() = Some(vec![]));
        sec(&y, "one");
        line(&y, &y.ok("✓"), "a", "first");
        line(&y, &y.warn("·"), "b", "second");
        fix(&y, "run this");
        sec(&y, "two");
        line(&y, &y.bad("✕"), "c", "third");
        let v = COLLECT.with(|c| c.borrow_mut().take()).unwrap();
        assert_eq!(v.iter().map(|s| (s.title.as_str(), s.rows.len())).collect::<Vec<_>>(), [("one", 2), ("two", 1)]);
        assert_eq!((v[0].rows[1].status, v[0].rows[1].fix.as_str()), ("note", "run this"));
        assert!(v[0].rows[0].fix.is_empty());
        assert_eq!(v[1].rows[0].status, "bad");
        assert!(!collecting(), "the collector is off again, so the text mode prints");
    }
}

#[cfg(test)]
mod handler_tests {
    use super::*;

    #[test]
    fn the_program_of_a_launcher_entry_is_its_first_exec_word() {
        assert_eq!(exec_program("[Desktop Entry]\nExec=neri-game open %f\n").as_deref(), Some("neri-game"));
        assert_eq!(exec_program("Exec=\"/opt/x y/app\" %U").as_deref(), Some("/opt/x"), "split at spaces, quotes trimmed (good enough to look the program up)");
        assert_eq!(exec_program("Name=x\n"), None);
        assert_eq!(exec_program("Exec=%f\n"), None);
    }

    #[test]
    fn a_default_that_points_nowhere_is_found_and_a_working_one_is_not() {
        let have = |p: &str| p == "neri-game";
        assert_eq!(judge_handler("", None, &have), Handler::Unset);
        assert_eq!(judge_handler("gone.desktop", None, &have), Handler::NoEntry("gone.desktop".into()));
        // what the owner's machine had: the Nemo-era entry whose program no longer exists
        assert_eq!(judge_handler("nemo-game-exe.desktop", Some("[Desktop Entry]\nExec=nemo-game open %f\n"), &have), Handler::Dead("nemo-game-exe.desktop".into(), "nemo-game".into()));
        assert_eq!(judge_handler("neri-game-exe.desktop", Some("[Desktop Entry]\nExec=neri-game open %f\n"), &have), Handler::Ok("neri-game".into()));
    }

    #[test]
    fn an_old_greeter_is_told_from_a_new_one_by_the_wrapper_name() {
        assert!(!greeter_knows_wrapper(b"\x7fELF ... neri-greet 3.4.2 /usr/local/bin ..."));
        assert!(greeter_knows_wrapper(b"\x7fELF ... /usr/local/lib/neri/neri-session ..."));
    }
}

#[cfg(test)]
mod sleep_tests {
    use super::sleep_trap;

    // K-36: the trap is sleep masked while the lid or the suspend key still ask for it
    #[test]
    fn a_masked_sleep_with_a_lid_that_suspends_is_the_trap() {
        assert!(sleep_trap(true, "suspend", "ignore"));
        assert!(sleep_trap(true, "ignore", "suspend"));
        assert!(!sleep_trap(true, "lock", "ignore"), "the lid only locks: no retry loop");
        assert!(!sleep_trap(false, "suspend", "suspend"), "sleep is allowed: the lid works");
    }
}

#[cfg(test)]
mod sound_tests {
    use super::sound_server;

    #[test]
    fn the_sound_server_is_read_from_pactl_info() {
        assert_eq!(sound_server("Server String: /run/user/1000/pulse/native\nServer Name: PulseAudio (on PipeWire 1.4.9)\n"), "pipewire");
        assert_eq!(sound_server("Server Name: pulseaudio\nServer Version: 17.0\n"), "pulseaudio");
        assert_eq!(sound_server(""), "none");
        assert_eq!(sound_server("Connection failure: Connection refused\n"), "none");
    }
}
