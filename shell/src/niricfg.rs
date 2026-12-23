// Часть neri в конфиге niri. Конфиг niri — твой: neri его не переписывает, а подключается одной
// строкой include в начале (`neri niri connect`, первая настройка, установщик), так что всё, что
// написано в нём ниже, главнее. Своего конфига нет или это стартовый конфиг самого niri — neri
// кладёт свой стартовый (прежний — в копию рядом). Сама часть — файлы в ~/.config/neri/niri:
//   neri.kdl      его включает config.kdl: запуск шелла и те части ниже, что включены в настройках
//   base.kdl      вид niri от neri: ввод, раскладка окон, анимации, правила, окружение (niriLook)
//   colors.kdl cursor.kdl   цвета палитры и курсор, их пишет recolor (niriColors)
//   rules.kdl     размытие, игры, плавающие окна: Settings::fx_kdl (niriRules)
//   binds.kdl     клавиши и раскладки: keys.rs (niriKeys)
//   outputs.kdl   экраны: displays.rs (niriScreens)
// niri ≥ 26.04 понимает `include optional=true` и «~»; 25.11–26.03 — только обычный include:
// тогда путь относительный, а все части лежат всегда (пустые — с одной строкой комментария).

use crate::config::Settings;
use crate::dirs::niri_dir;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const BASE: &str = include_str!("../../config/niri/base.kdl");
const START: &str = include_str!("../../config/niri/config.kdl");

/// части в порядке включения: позже — главнее (у niri include позиционный)
// input.kdl после base.kdl: мышь и тачпад из настроек (скорость, ускорение, касание, прокрутка); пишется шеллом
const PARTS: [&str; 7] = ["base.kdl", "input.kdl", "colors.kdl", "cursor.kdl", "rules.kdl", "binds.kdl", "outputs.kdl"];

fn part_on(s: &Settings, part: &str) -> bool {
    match part {
        "base.kdl" | "input.kdl" => s.niri_look,
        "colors.kdl" | "cursor.kdl" => s.niri_colors,
        "rules.kdl" => s.niri_rules,
        "binds.kdl" => s.niri_keys,
        "outputs.kdl" => s.niri_screens,
        _ => false,
    }
}

/// конфиг niri, который он прочтёт: NIRI_CONFIG или ~/.config/niri/config.kdl
pub fn config_path() -> PathBuf {
    match std::env::var_os("NIRI_CONFIG") {
        Some(p) if !p.is_empty() => PathBuf::from(p),
        _ => neri_px::paths::config_dir().join("niri/config.kdl"),
    }
}

/// версия niri из `niri --version` («niri 26.04-neri.6 (…)», «niri 25.11 (…)»): (26, 4)
pub fn version() -> Option<(u32, u32)> {
    static V: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *V.get_or_init(|| {
        if std::env::var_os("NERI_FROZEN_NOW").is_some() {
            return None; // pictures do not depend on the installed niri
        }
        let o = std::process::Command::new("niri").arg("--version").output().ok()?;
        parse_version(&String::from_utf8_lossy(&o.stdout))
    })
}

fn parse_version(s: &str) -> Option<(u32, u32)> {
    let v = s.split_whitespace().nth(1)?;
    let mut it = v.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty());
    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
}

/// niri ≥ 26.04: include optional=true и «~». Версию не узнать — считаем новой
pub fn modern() -> bool {
    version().is_none_or(|v| v >= (26, 4))
}

/// include появился в niri 25.11: раньше подключиться нечем
pub fn too_old() -> bool {
    version().is_some_and(|v| v < (25, 11))
}

fn include(path: &str) -> String {
    if modern() {
        format!("include optional=true {}", crate::keys::kdl_str(path))
    } else {
        format!("include {}", crate::keys::kdl_str(path))
    }
}

/// путь от папки from до файла to («../neri/niri/neri.kdl»)
fn relative(from: &Path, to: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if same == 0 {
        return to.display().to_string();
    }
    let mut p = PathBuf::new();
    for _ in same..a.len() {
        p.push("..");
    }
    for c in &b[same..] {
        p.push(c);
    }
    p.display().to_string()
}

/// строка include части neri для config.kdl
fn our_include(cfg: &Path) -> String {
    let target = niri_dir().join("neri.kdl");
    if modern() {
        let p = match target.strip_prefix(neri_px::paths::home()) {
            Ok(r) => format!("~/{}", r.display()),
            Err(_) => target.display().to_string(),
        };
        include(&p)
    } else if std::fs::symlink_metadata(config_path()).is_ok_and(|m| m.file_type().is_symlink()) {
        // niri до 26.04 без «~»: относительный путь считался бы от настоящего файла, а niri грузит ссылку
        // (stow, репозиторий настроек) и ищет его от неё — полный путь верен при любом раскладе
        include(&target.display().to_string())
    } else {
        include(&relative(cfg.parent().unwrap_or(Path::new("/")), &target))
    }
}

const BLOCK_HEAD: &str = "// neri: its niri look, keys, window rules, colours and screens (~/.config/neri/niri).\n// What you write below wins. `neri niri disconnect` takes these lines out.\n";

fn is_our_include(l: &str) -> bool {
    let t = l.trim_start();
    t.starts_with("include") && t.contains("neri/niri/neri.kdl")
}

/// neri подключён: в конфиге есть include его neri.kdl
pub fn connected(text: &str) -> bool {
    text.lines().any(is_our_include)
}

/// niri в PATH
fn niri_exe() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join("niri")).find(|p| p.is_file())
}

/// `needle` — кусок файла `file`; файл отображается в память, а не читается (бинарь niri — десятки МБ)
fn file_contains(file: &Path, needle: &[u8]) -> bool {
    use std::os::unix::io::AsRawFd;
    let Ok(f) = std::fs::File::open(file) else { return false };
    let len = f.metadata().map(|m| m.len() as usize).unwrap_or(0);
    if needle.is_empty() || len < needle.len() {
        return false;
    }
    // SAFETY: отображение только для чтения своего открытого файла, снимается здесь же; memmem не
    // выходит за переданные длины
    unsafe {
        let m = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0);
        if m == libc::MAP_FAILED {
            return false;
        }
        let hit = !libc::memmem(m, len, needle.as_ptr().cast(), needle.len()).is_null();
        libc::munmap(m, len);
        hit
    }
}

/// конфиг — тот самый, что niri пишет при первом запуске, без единой правки: его текст вшит в бинарь
/// niri. Поправленный руками (первая строка та же) — уже твой конфиг, его заменять нельзя
fn niri_default(text: &str) -> bool {
    text.trim_start().starts_with("// This config is in the KDL format: https://kdl.dev") && niri_exe().is_some_and(|n| file_contains(&n, text.as_bytes()))
}

/// файл, который на самом деле правится: ссылка (stow, свой репозиторий настроек) — то, куда она
/// ведёт; запись поверх ссылки превратила бы её в обычный файл. Ссылка в /nix/store (конфиг собрал
/// home-manager) только для чтения: строку человек добавит сам
fn real_config(cfg: &Path) -> Result<PathBuf, String> {
    if !std::fs::symlink_metadata(cfg).is_ok_and(|m| m.file_type().is_symlink()) {
        return Ok(cfg.to_path_buf());
    }
    let real = std::fs::canonicalize(cfg).unwrap_or_else(|_| cfg.to_path_buf());
    if real.starts_with("/nix/store") {
        return Err(crate::tf!("{} собран Nix: добавь в него сам строку\n  {}", "{} is built by Nix: add this line to it yourself\n  {}", "{} é gerado pelo Nix: adicione esta linha você mesmo\n  {}", neri_px::paths::pretty(cfg), our_include(cfg)));
    }
    Ok(real)
}

/// метка «neri убрали из конфига niri нарочно»: обновление не подключит его обратно
fn off_mark() -> PathBuf {
    crate::config::state_dir().join("niri-off")
}

/// программы, которые спорят с neri, если конфиг niri их запускает: вид спора — для подписи
const OTHERS: &[(&str, &str)] = &[
    ("waybar", "bar"),
    ("ironbar", "bar"),
    ("yambar", "bar"),
    ("hyprpanel", "bar"),
    ("eww", "bar"),
    ("quickshell", "shell"),
    ("qs", "shell"),
    ("noctalia-shell", "shell"),
    ("dms", "shell"),
    ("ags", "shell"),
    ("mako", "notif"),
    ("dunst", "notif"),
    ("swaync", "notif"),
    ("fnott", "notif"),
    ("swaybg", "wall"),
    ("swww-daemon", "wall"),
    ("swayidle", "idle"),
    ("hypridle", "idle"),
];

/// чужая программа в конфиге niri: строка spawn-at-startup с ней
#[derive(Clone, Debug)]
pub struct Other {
    pub prog: &'static str,
    pub kind: &'static str,
    /// строка целиком, как в файле: по ней и закомментируем (номер мог уехать)
    pub line: String,
}

/// первое слово команды в строке spawn: имя программы без пути
fn spawned(l: &str) -> Option<&str> {
    let t = l.trim_start();
    let rest = t.strip_prefix("spawn-at-startup").or_else(|| t.strip_prefix("spawn-sh-at-startup"))?;
    let cmd = rest.trim_start().strip_prefix('"')?;
    let first = cmd.split(['"', ' ']).next()?;
    Some(first.rsplit('/').next().unwrap_or(first))
}

/// что в конфиге niri (только в нём самом, не в его include) запускает второй бар, свои
/// уведомления, обои или ожидание
pub fn others() -> Vec<Other> {
    let Ok(text) = std::fs::read_to_string(config_path()) else { return vec![] };
    let mut v: Vec<Other> = vec![];
    for l in text.lines() {
        let Some(p) = spawned(l) else { continue };
        if let Some((prog, kind)) = OTHERS.iter().find(|(n, _)| *n == p) {
            if !v.iter().any(|o| o.prog == *prog) {
                v.push(Other { prog, kind, line: l.to_string() });
            }
        }
    }
    v
}

/// закомментировать запуск чужой программы (копия файла — рядом); вернуть — убрать «// neri: »
pub fn comment_out(o: &Other) -> Result<String, String> {
    let cfg = real_config(&config_path())?;
    let text = std::fs::read_to_string(&cfg).map_err(|e| e.to_string())?;
    if !text.lines().any(|l| l == o.line) {
        return Err(crate::tf!("строки с {} в конфиге уже нет", "the {} line is no longer in the config", "a linha do {} já não está na configuração", o.prog));
    }
    let new: Vec<String> = text.lines().map(|l| if l == o.line { format!("// neri: {l}") } else { l.to_string() }).collect();
    let saved = backup(&cfg, &text)?;
    crate::config::write_atomic(&cfg, &(new.join("\n") + "\n")).map_err(|e| e.to_string())?;
    if let Err(e) = validate(&cfg) {
        let _ = crate::config::write_state(&cfg, &text, "the niri config (putting the copy back)");
        return Err(e);
    }
    Ok(crate::tf!("{} больше не запускается со входом (копия: {})", "{} no longer starts at login (a copy: {})", "{} não inicia mais com o login (cópia: {})", o.prog, neri_px::paths::pretty(&saved)))
}

/// конфиг, который neri до 3.0 писал целиком (его перезаписывало каждое обновление)
fn old_neri(text: &str) -> bool {
    (text.contains("NERI // niri") && text.contains("\"neri-binds.kdl\"")) || (text.contains("YAMI // niri") && text.contains("\"yami-binds.kdl\""))
}

/// the line of neri.kdl that starts the shell. The default is a loop: the shell is started again when it ends with an error (a clean exit
/// stays quit), at most ten times, and every exit status is written to `shell-exits.log` (time and status; 137 is a kill) so there is a reason
/// on record. With `session_units` on, systemd starts it as a service instead (`neri session enable`): the environment the shell needs is handed
/// over first, because a service started from the user manager would not have niri's.
pub fn shell_start_line(set: &Settings) -> String {
    if set.session_units {
        return "spawn-sh-at-startup \"systemctl --user import-environment WAYLAND_DISPLAY NIRI_SOCKET XDG_CURRENT_DESKTOP XDG_SESSION_TYPE DISPLAY; systemctl --user start neri-session.target\"".into();
    }
    "spawn-sh-at-startup \"n=0; until neri-shell; do rc=$?; [ -S $XDG_RUNTIME_DIR/$WAYLAND_DISPLAY ] || break; mkdir -p $HOME/.local/state/neri; echo $(date +%s) $rc >> $HOME/.local/state/neri/shell-exits.log; n=$((n+1)); [ $n -ge 10 ] && break; sleep 1; done\"".into()
}

/// часть neri: base.kdl из своей копии и neri.kdl по настройкам. Пишется, только если другая:
/// каждая запись — перечитывание конфига niri
/// мышь и тачпад из настроек: по умолчанию ровно то, что раньше стояло в base.kdl (плоская мышь, касание, прокрутка как на телефоне)
pub fn input_kdl(s: &Settings) -> String {
    let speed = |v: f32| format!("{:.1}", v.clamp(-1.0, 1.0));
    let profile = |adaptive: bool| if adaptive { "adaptive" } else { "flat" };
    let mut t = String::from("// neri: written by neri-shell from settings → devices → mouse and touchpad, do not edit.\ninput {\n");
    t.push_str(&format!("    mouse {{\n        accel-profile \"{}\"\n        accel-speed {}\n    }}\n", profile(s.mouse_accel), speed(s.mouse_speed)));
    t.push_str(&format!("    touchpad {{\n        accel-profile \"{}\"\n        accel-speed {}\n", profile(s.touchpad_accel), speed(s.touchpad_speed)));
    if s.touchpad_tap {
        t.push_str("        tap\n");
    }
    if s.touchpad_natural {
        t.push_str("        natural-scroll\n");
    }
    t.push_str("    }\n}\n");
    t
}

pub fn write_neri(set: &Settings) {
    let d = niri_dir();
    crate::config::mkdirs(&d);
    put(&d.join("base.kdl"), BASE);
    put(&d.join("input.kdl"), &input_kdl(set));
    let mut t = String::from(
        "// neri: written by neri-shell at every start and when its settings change, do not edit.\n\
         // Your niri config.kdl includes this file; what you write there after the include wins.\n\
         // The parts are switched in neri's settings → system → niri.\n",
    );
    for p in PARTS {
        if part_on(set, p) {
            t.push_str(&include(p));
            t.push('\n');
        }
    }
    t.push_str("\n// the shell (a second copy exits by itself) and the clipboard history\n");
    t.push_str(&shell_start_line(set));
    t.push('\n');
    // password managers mark what they copy (x-kde-passwordManagerHint): such text never goes into the history
    t.push_str("spawn-sh-at-startup \"wl-paste --type text --watch sh -c 'wl-paste --list-types | grep -qx x-kde-passwordManagerHint && exit 0; exec cliphist store'\"\n");
    t.push_str("spawn-sh-at-startup \"wl-paste --type image --watch cliphist store\"\n");
    put(&d.join("neri.kdl"), &t);
    // старый niri: include без optional — файл должен быть, хоть и пустой
    if !modern() {
        for p in PARTS {
            let f = d.join(p);
            if !f.exists() {
                let _ = crate::config::write_state(&f, "// neri: empty for now, the shell writes it\n", "an empty part of neri's niri config");
            }
        }
    }
}

fn put(p: &Path, text: &str) {
    if std::fs::read_to_string(p).ok().as_deref() != Some(text) {
        let _ = crate::config::write_state(p, text, "a part of neri's niri config");
    }
}

/// стартовый конфиг: свой, со строкой include под этот niri; от neri до 3.0 остаётся user.kdl
fn start_config(cfg: &Path, old: Option<&str>) -> String {
    let line = our_include(cfg);
    let mut t: String = START.lines().map(|l| if is_our_include(l) { line.clone() } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    if old.is_some_and(old_neri) && cfg.with_file_name("user.kdl").exists() {
        t.push_str(&format!("\n// your tweaks from before neri 3.0\n{}\n", include("user.kdl")));
    }
    t
}

/// свой конфиг: строки neri — после шапки из комментариев, всё остальное ниже и главнее
fn insert_block(text: &str, cfg: &Path) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| !(l.trim().is_empty() || l.trim_start().starts_with("//"))).unwrap_or(lines.len());
    let mut out = lines[..at].join("\n");
    if !out.is_empty() && !out.ends_with("\n\n") {
        out.push_str(if out.ends_with('\n') { "\n" } else { "\n\n" });
    }
    out.push_str(BLOCK_HEAD);
    out.push_str(&our_include(cfg));
    out.push_str("\n\n");
    out.push_str(&lines[at..].join("\n"));
    out.push('\n');
    out
}

/// копия рядом с конфигом: config.kdl.bak-neri-ГГГГММДД-ЧЧММСС
fn backup(cfg: &Path, text: &str) -> Result<PathBuf, String> {
    let t = neri_px::time::local_now();
    let name = format!("{}.bak-neri-{:04}{:02}{:02}-{:02}{:02}{:02}", cfg.file_name().and_then(|n| n.to_str()).unwrap_or("config.kdl"), t.year, t.mon, t.day, t.hour, t.min, t.sec);
    let mut p = cfg.with_file_name(&name);
    let mut n = 2;
    while p.exists() {
        p = cfg.with_file_name(format!("{name}-{n}"));
        n += 1;
    }
    std::fs::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

/// niri сам проверяет конфиг (есть niri в PATH); ошибка — его последние строки
pub(crate) fn validate(cfg: &Path) -> Result<(), String> {
    // niri is asked with a time limit: a hung check must never hang the shell or a config write (a check that cannot finish judges nothing)
    let Ok(child) = std::process::Command::new("niri").arg("validate").arg("-c").arg(cfg).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn() else { return Ok(()) };
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let o = match rx.recv_timeout(std::time::Duration::from_secs(15)) {
        Ok(Ok(o)) => o,
        Ok(Err(_)) => return Ok(()),
        Err(_) => {
            eprintln!("neri: `niri validate` did not finish in 15 s: the config is not judged");
            // SAFETY: SIGKILL to the child process this function started
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            return Ok(());
        }
    };
    if o.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&o.stderr);
    let tail: Vec<&str> = err.lines().filter(|l| !l.trim().is_empty()).collect();
    Err(tail[tail.len().saturating_sub(4)..].join("\n"))
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    /// своего конфига нет, стартовый niri или старый neri — свой стартовый; иначе строка в начало
    Auto,
    /// свой стартовый конфиг в любом случае (прежний — в копию)
    Replace,
    /// только строка include, даже в стартовый конфиг niri
    Insert,
}

#[derive(Clone, Debug, Default)]
pub struct Status {
    pub path: PathBuf,
    pub exists: bool,
    pub connected: bool,
    /// конфиг — стартовый от самого niri: его лучше заменить своим
    pub niri_default: bool,
}

pub fn status() -> Status {
    let path = config_path();
    let text = std::fs::read_to_string(&path).ok();
    Status { exists: text.is_some(), connected: text.as_deref().is_some_and(connected), niri_default: text.as_deref().is_some_and(niri_default), path }
}

/// подключить neri к конфигу niri; Ok — что сделано (для человека)
pub fn connect(mode: Mode) -> Result<String, String> {
    if too_old() {
        let (a, b) = version().unwrap_or_default();
        return Err(crate::tf!("niri {}.{:02} не умеет include: нужен niri 25.11 или новее", "niri {}.{:02} has no include: Neri needs niri 25.11 or newer", "o niri {}.{:02} não tem include: o Neri precisa do niri 25.11 ou mais novo", a, b));
    }
    crate::dirs::migrate();
    write_neri(&Settings::load());
    let cfg = real_config(&config_path())?;
    let old = std::fs::read_to_string(&cfg).ok();
    // заменить просили явно — заменяем; иначе подключённый конфиг трогать незачем
    if mode != Mode::Replace && old.as_deref().is_some_and(connected) {
        crate::config::rm_file(off_mark());
        return Ok(crate::tf!("neri уже подключён к {}", "neri is already in {}", "o neri já está em {}", neri_px::paths::pretty(&cfg)));
    }
    let fresh = match (&old, mode) {
        (None, _) | (Some(_), Mode::Replace) => true,
        (Some(t), Mode::Auto) => niri_default(t) || old_neri(t),
        (Some(_), Mode::Insert) => false,
    };
    let text = if fresh { start_config(&cfg, old.as_deref()) } else { insert_block(old.as_deref().unwrap_or(""), &cfg) };
    let saved = match old.as_deref() {
        Some(t) if !old_neri(t) => Some(backup(&cfg, t)?),
        _ => None,
    };
    if let Some(d) = cfg.parent() {
        crate::config::mkdirs(d);
    }
    crate::config::write_atomic(&cfg, &text).map_err(|e| format!("{}: {e}", cfg.display()))?;
    if let Err(e) = validate(&cfg) {
        match &old {
            Some(t) => {
                let _ = crate::config::write_state(&cfg, t, "the niri config (putting the copy back)");
            }
            None => {
                crate::config::rm_file(&cfg);
            }
        }
        return Err(crate::tf!("niri не принял конфиг, всё как было:\n{}", "niri rejected the config, nothing changed:\n{}", "o niri recusou a configuração, nada mudou:\n{}", e));
    }
    crate::config::rm_file(off_mark());
    let what = if fresh { crate::tf!("стартовый конфиг neri: {}", "neri's starting config: {}", "configuração inicial do neri: {}", neri_px::paths::pretty(&cfg)) } else { crate::tf!("одна строка neri в начале {}", "one neri line at the top of {}", "uma linha do neri no início de {}", neri_px::paths::pretty(&cfg)) };
    Ok(match saved {
        Some(b) => format!("{what} ({} {})", crate::tf!("прежний —", "the previous one is", "o anterior está em"), neri_px::paths::pretty(&b)),
        None => what,
    })
}

/// убрать строки neri из конфига niri (его вид, клавиши и правила уходят со следующим перечитыванием)
pub fn disconnect() -> Result<String, String> {
    let cfg = real_config(&config_path())?;
    let Ok(text) = std::fs::read_to_string(&cfg) else { return Ok(crate::tf!("конфига niri нет", "no niri config", "sem configuração do niri")) };
    if !connected(&text) {
        return Ok(crate::tf!("neri и так не подключён", "neri is not connected", "o Neri não está conectado"));
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut drop = vec![false; lines.len()];
    for (i, l) in lines.iter().enumerate() {
        if is_our_include(l) {
            drop[i] = true;
            // наши комментарии прямо над строкой
            let mut j = i;
            while j > 0 && BLOCK_HEAD.lines().any(|h| h == lines[j - 1]) {
                j -= 1;
                drop[j] = true;
            }
        }
    }
    // пустая строка, которую добавил connect, уходит вместе с блоком: две пустые подряд — одна
    for i in 1..lines.len() {
        if drop[i - 1] && !drop[i] && lines[i].trim().is_empty() && (0..i).rev().find(|&j| !drop[j]).is_none_or(|j| lines[j].trim().is_empty()) {
            drop[i] = true;
        }
    }
    let out: Vec<&str> = lines.iter().zip(&drop).filter(|(_, d)| !**d).map(|(l, _)| *l).collect();
    crate::config::write_atomic(&cfg, &(out.join("\n") + "\n")).map_err(|e| e.to_string())?;
    if let Err(e) = validate(&cfg) {
        // K-05: put the old file back, and if even that fails say so: the niri config is then the broken one
        return Err(match crate::config::write_atomic(&cfg, &text) {
            Ok(()) => e,
            Err(w) => format!("{e}; and the old file could not be put back ({w}): {}", cfg.display()),
        });
    }
    crate::config::mkdirs(crate::config::state_dir());
    let _ = crate::config::write_state(&off_mark(), "", "the mark that neri's niri lines are off");
    Ok(crate::tf!("строки neri убраны из {}", "neri's lines are out of {}", "as linhas do neri saíram de {}", neri_px::paths::pretty(&cfg)))
}

/// после переименований (yami → nemo → neri): include в config.kdl ведёт на ~/.config/neri/niri/neri.kdl, а не на
/// прежний файл, который уехал вместе с папкой настроек. Правятся строка include и комментарии шапки; без этого
/// `connect` добавил бы второй блок (найдено в ВМ при обновлении 3.3.1 → neri)
// прежние имена собраны по кускам: инструмент переименования (tools/rebrand.py) не должен их трогать
pub const OLD_NAMES: [&str; 2] = ["yami", concat!("ne", "mo")];

pub fn migrate_renamed(niri: &Path) {
    let Ok(cfg) = real_config(&niri.join("config.kdl")) else { return };
    let Ok(text) = std::fs::read_to_string(&cfg) else { return };
    let Some(fixed) = renamed_text(&text) else { return };
    // новая часть уже на месте: niri перечитывает config.kdl сразу после записи
    write_neri(&Settings::load());
    let _ = crate::config::write_state(&cfg, &fixed, "the niri config (renamed lines)");
    for o in OLD_NAMES {
        crate::config::rm_file(niri_dir().join(format!("{o}.kdl")));
    }
}

/// текст config.kdl со строкой include и шапкой под новое имя; None — прежних имён в нём нет
pub fn renamed_text(text: &str) -> Option<String> {
    let old_inc = |l: &str| OLD_NAMES.iter().find(|o| l.trim_start().starts_with("include") && l.contains(&format!("{o}/niri/{o}.kdl"))).copied();
    if !text.lines().any(|l| old_inc(l).is_some()) {
        return None;
    }
    let ours = text.lines().any(is_our_include);
    let mut out: Vec<String> = vec![];
    for l in text.lines() {
        let t = l.trim_start();
        if let Some(o) = old_inc(l) {
            // уже есть новая строка (например, второй блок от прежнего обновления): старая просто уходит
            if !ours {
                out.push(l.replace(&format!("{o}/niri/{o}.kdl"), "neri/niri/neri.kdl"));
            }
        } else if t.starts_with("//") {
            let mut l = l.to_string();
            for o in OLD_NAMES {
                l = l.replace(&format!("~/.config/{o}/niri"), "~/.config/neri/niri").replace(&format!("`{o} niri"), "`neri niri").replace(&format!("// {o}:"), "// neri:").replace(&format!("yours. {o} adds"), "yours. neri adds").replace(&format!("in {o}'s settings"), "in neri's settings");
            }
            out.push(l);
        } else {
            out.push(l.to_string());
        }
    }
    // шапка блока могла остаться дважды подряд (старая и новая): одна
    let head: Vec<&str> = BLOCK_HEAD.lines().collect();
    let mut i = 0;
    while i + 2 * head.len() <= out.len() {
        if (0..head.len()).all(|k| out[i + k] == head[k]) {
            let mut j = i + head.len();
            while j < out.len() && out[j].trim().is_empty() {
                j += 1;
            }
            if j + head.len() <= out.len() && (0..head.len()).all(|k| out[j + k] == head[k]) {
                out.drain(i..j);
                continue;
            }
        }
        i += 1;
    }
    Some(out.join("\n") + "\n")
}

/// конфиг до 3.0, который neri писал целиком: теперь стартовый, со строкой include; свой config.kdl,
/// где кто-то включал наши старые файлы, — эти include заменяет одна строка
pub fn migrate_old_config(niri: &Path) {
    let Ok(cfg) = real_config(&niri.join("config.kdl")) else { return };
    let Ok(text) = std::fs::read_to_string(&cfg) else { return };
    let new = if old_neri(&text) {
        start_config(&cfg, Some(&text))
    } else {
        let olds: Vec<String> = crate::dirs::OLD_NIRI.iter().map(|(o, _)| format!("\"{o}\"")).chain(["\"neri-local.kdl\"".to_string()]).collect();
        if !text.lines().any(|l| l.trim_start().starts_with("include") && olds.iter().any(|o| l.contains(o.as_str()))) {
            return;
        }
        let kept: Vec<&str> = text.lines().filter(|l| !(l.trim_start().starts_with("include") && olds.iter().any(|o| l.contains(o.as_str())))).collect();
        let t = kept.join("\n") + "\n";
        if connected(&t) {
            t
        } else {
            insert_block(&t, &cfg)
        }
    };
    if new != text {
        let _ = crate::config::write_state(&cfg, &new, "the niri config (renamed lines)");
    }
}

/// only the generated rules part (the windows that are making sound changed: no need to write the keys and the look again)
pub fn write_rules() {
    let set = Settings::load();
    let lvl = crate::niri::config_level(crate::niri::fork_level());
    put(&niri_dir().join("rules.kdl"), &set.fx_kdl(lvl, false));
}

/// всё, что шелл пишет сам при старте, — для установщика и терминала (`neri niri write`)
pub fn write_all() {
    crate::dirs::migrate();
    let set = Settings::load();
    write_neri(&set);
    crate::keys::write(&set);
    let lvl = crate::niri::config_level(crate::niri::fork_level());
    let p = niri_dir().join("rules.kdl");
    put(&p, &set.fx_kdl(lvl, false));
}

pub fn cli(y: &crate::cmd::Sty, args: &[&str]) -> i32 {
    match args.first().copied().unwrap_or("status") {
        "status" => {
            let s = status();
            let v = version().map(|(a, b)| format!("{a}.{b:02}")).unwrap_or_else(|| "?".into());
            println!("{} {}", y.dim("niri"), v);
            println!("{} {}", y.dim(&crate::tf!("конфиг", "config", "configuração")), neri_px::paths::pretty(&s.path));
            let state = if !s.exists {
                crate::tf!("нет: `neri niri connect` положит стартовый", "missing: `neri niri connect` writes a starting one", "ausente: `neri niri connect` cria uma inicial")
            } else if s.connected {
                crate::tf!("neri подключён", "neri is connected", "o Neri está conectado")
            } else if s.niri_default {
                crate::tf!("стартовый конфиг niri, Neri не подключён: `neri niri connect`", "niri's starting config, Neri not connected: `neri niri connect`", "configuração inicial do niri, o Neri não está conectado: `neri niri connect`")
            } else {
                crate::tf!("твой конфиг, Neri не подключён: `neri niri connect` добавит одну строку", "your config, Neri not connected: `neri niri connect` adds one line", "sua configuração, o Neri não está conectado: `neri niri connect` adiciona uma linha")
            };
            println!("{} {}", y.dim(&crate::tf!("состояние", "state", "estado")), state);
            let set = Settings::load();
            let parts: Vec<&str> = PARTS.iter().filter(|p| part_on(&set, p)).copied().collect();
            println!("{} {}", y.dim(&crate::tf!("части", "parts", "partes")), parts.join(" "));
            0
        }
        "start-line" => {
            // the line that starts the shell, for the default settings (tools/resilience.sh tests exactly this one)
            println!("{}", shell_start_line(&Settings::default()));
            0
        }
        "connect" => {
            // обновление и починка (`--update`): если neri убрали из конфига нарочно, так и остаётся
            if args.contains(&"--unless-off") && off_mark().exists() {
                println!("{}", crate::tf!("neri убран из конфига niri, оставляю так (neri niri connect вернёт)", "neri was taken out of niri's config, leaving it so (neri niri connect brings it back)", "o Neri foi removido da configuração do niri, deixando assim (neri niri connect o traz de volta)"));
                return 0;
            }
            let mode = if args.contains(&"--replace") {
                Mode::Replace
            } else if args.contains(&"--insert") {
                Mode::Insert
            } else {
                Mode::Auto
            };
            report(y, connect(mode))
        }
        "disconnect" => report(y, disconnect()),
        "write" => {
            write_all();
            // установщик ждёт ответа: часть, которую niri не примет, остановит обновление, и точка
            // отката вернёт прежние файлы
            let cfg = config_path();
            if status().connected {
                if let Err(e) = validate(&cfg) {
                    eprintln!("{} {}\n{e}", y.bad("✗"), crate::tf!("niri не принимает часть neri", "niri rejects neri's part", "o niri recusa a parte do neri"));
                    return 1;
                }
            }
            0
        }
        "guard" => {
            // at login and by hand: a broken niri config is replaced by the last good copy (the broken one is kept beside it)
            match crate::cfgguard::guard() {
                Ok(m) => {
                    println!("{} {m}", y.ok("✓"));
                    0
                }
                Err(e) => {
                    eprintln!("{} {e}", y.bad("✗"));
                    1
                }
            }
        }
        _ => {
            eprintln!("neri niri status | connect [--replace|--insert|--unless-off] | disconnect | write | guard");
            2
        }
    }
}

fn report(y: &crate::cmd::Sty, r: Result<String, String>) -> i32 {
    match r {
        Ok(m) => {
            println!("{} {m}", y.ok("✓"));
            0
        }
        Err(e) => {
            eprintln!("{} {e}", y.bad("✗"));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    /// переменные сеанса читают ВСЕ программы, и старые тоже: список короткий, у каждой своя причина, а то, что ломает старые
    /// программы, сюда не попадает (SDL_VIDEODRIVER со списком драйверов клал игры на старом SDL2: «wayland,x11 not available»)
    #[test]
    fn environment_variables_are_a_short_audited_list() {
        let allowed: &[(&str, &str)] = &[
            ("ELECTRON_OZONE_PLATFORM_HINT", "Electron picks Wayland when it can, ignored by old versions"),
            ("QT_QPA_PLATFORM", "a fallback list (wayland;xcb) that Qt parses itself"),
            ("QT_QPA_PLATFORMTHEME", "Qt apps take the palette from qt6ct"),
            ("QT_WAYLAND_DISABLE_WINDOWDECORATION", "the compositor and the apps draw the frame, not Qt"),
            ("MOZ_ENABLE_WAYLAND", "Firefox on Wayland (default in new versions, harmless)"),
            ("GTK_USE_PORTAL", "file dialogs through the portal (neri-files)"),
            ("GDK_DEBUG", "portals: GTK uses the portal for dialogs"),
            ("PLASMA_INTEGRATION_USE_PORTAL", "KDE apps use the portal for dialogs"),
            ("GDK_BACKEND", "a fallback list (wayland,x11) that GTK parses itself"),
            ("XDG_CURRENT_DESKTOP", "portals and apps choose their backends by it"),
            ("XDG_SESSION_TYPE", "apps ask whether the session is Wayland"),
        ];
        let forbidden = ["SDL_VIDEODRIVER", "SDL_VIDEO_DRIVER", "DISPLAY", "WAYLAND_DISPLAY", "LD_PRELOAD", "LD_LIBRARY_PATH", "QT_QPA_PLATFORM_PLUGIN_PATH"];
        let block = BASE.split("environment {").nth(1).and_then(|r| r.split("\n}").next()).expect("an environment block");
        let names: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).filter_map(|l| l.split_whitespace().next()).collect();
        assert!(names.len() >= allowed.len() - 1, "the block was parsed: {names:?}");
        for n in &names {
            assert!(!forbidden.contains(n), "{n} must not be set for the whole session (it breaks old programs); set it per launch");
            assert!(allowed.iter().any(|(a, _)| a == n), "{n} is not in the audited list: add it with its reason (and think about old programs first)");
        }
    }

    use super::*;

    #[test]
    fn versions_and_paths() {
        assert_eq!(parse_version("niri 26.04-neri.6 (78cbb03a)"), Some((26, 4)));
        assert_eq!(parse_version("niri 25.11 (abc)"), Some((25, 11)));
        assert_eq!(relative(Path::new("/h/.config/niri"), Path::new("/h/.config/neri/niri/neri.kdl")), "../neri/niri/neri.kdl");
    }

    #[test]
    fn a_text_inside_a_binary_is_found_whole() {
        let d = neri_px::paths::private_tmp("neri-test-niri").unwrap();
        let f = d.join("niri");
        std::fs::write(&f, b"\x7fELF\0\0// config\nbinds {}\n\0\0tail").unwrap();
        assert!(file_contains(&f, b"// config\nbinds {}\n"));
        assert!(!file_contains(&f, b"// config\nbinds {}\n// my tweak\n"));
        assert!(!file_contains(&f, b""));
        crate::config::rm_dir(d);
    }

    #[test]
    fn spawned_programs() {
        assert_eq!(super::spawned(r#"spawn-at-startup "waybar""#), Some("waybar"));
        assert_eq!(super::spawned(r#"  spawn-at-startup "/usr/bin/mako" "--x""#), Some("mako"));
        assert_eq!(super::spawned(r#"spawn-sh-at-startup "qs -c noctalia-shell""#), Some("qs"));
        assert_eq!(super::spawned(r#"// spawn-at-startup "waybar""#), None);
        assert_eq!(super::spawned("binds {"), None);
    }

    #[test]
    fn our_lines_go_after_the_header_and_come_out_whole() {
        let cfg = Path::new("/tmp/x/config.kdl");
        let mine = "// my niri\n// header\n\ninput {\n}\nbinds {\n}\n";
        let t = insert_block(mine, cfg);
        assert!(connected(&t));
        let at = t.find("include").unwrap();
        assert!(at > t.find("// header").unwrap() && at < t.find("input {").unwrap());
        assert!(!connected(mine));
    }
}

#[cfg(test)]
mod rename_tests {
    use super::*;

    /// найдено в ВМ: обновление 3.3.1 → neri оставляло старую строку include и добавляло второй блок
    #[test]
    fn the_old_include_becomes_ours_once() {
        let o = concat!("ne", "mo");
        let old = format!("// niri's config: yours. {o} adds itself with the one include line below\n\n// {o}: its niri look, keys, window rules, colours and screens (~/.config/{o}/niri).\n// What you write below wins. `{o} niri disconnect` takes these lines out.\ninclude optional=true \"~/.config/{o}/niri/{o}.kdl\"\n\ninput {{ }}\n");
        let t = renamed_text(&old).expect("the old include is found");
        assert_eq!(t.matches("neri/niri/neri.kdl").count(), 1, "{t}");
        assert!(!t.contains(&format!("{o}/niri")), "{t}");
        assert!(t.starts_with(BLOCK_HEAD.lines().next().map(|_| "// niri's config: yours. neri adds").unwrap()), "{t}");
        assert!(t.contains("input { }"), "the person's lines stay");
        assert!(connected(&t));
        assert_eq!(renamed_text(&t), None, "nothing to do the second time");
    }

    #[test]
    fn a_doubled_block_is_folded_into_one() {
        let o = concat!("ne", "mo");
        let doubled = format!("{BLOCK_HEAD}\n{BLOCK_HEAD}include optional=true \"~/.config/{o}/niri/{o}.kdl\"\n\ninclude optional=true \"~/.config/neri/niri/neri.kdl\"\n");
        let t = renamed_text(&doubled).unwrap();
        assert_eq!(t.matches("neri/niri/neri.kdl").count(), 1, "{t}");
        assert_eq!(t.matches(BLOCK_HEAD.lines().next().unwrap()).count(), 1, "{t}");
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn the_default_input_part_is_what_base_kdl_used_to_say() {
        let t = input_kdl(&Settings::default());
        // раньше в base.kdl: мышь плоская, у тачпада касание и прокрутка как на телефоне; профиль и скорость тачпада — по умолчанию libinput (адаптивный, 0)
        assert!(t.contains("mouse {\n        accel-profile \"flat\"\n        accel-speed 0.0"), "{t}");
        assert!(t.contains("accel-profile \"adaptive\"") && t.contains("        tap\n") && t.contains("        natural-scroll\n"), "{t}");
    }

    #[test]
    fn the_input_part_follows_the_settings_and_clamps_the_speed() {
        let mut s = Settings::default();
        (s.mouse_speed, s.mouse_accel, s.touchpad_speed, s.touchpad_tap, s.touchpad_natural) = (0.4, true, -5.0, false, false);
        let t = input_kdl(&s);
        assert!(t.contains("accel-profile \"adaptive\"\n        accel-speed 0.4"), "{t}");
        assert!(t.contains("accel-speed -1.0") && !t.contains("tap") && !t.contains("natural-scroll"), "{t}");
    }
}
