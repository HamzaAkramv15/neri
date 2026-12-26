// Команды шеллу: `neri-shell msg launcher` → сокет $XDG_RUNTIME_DIR/neri-shell.sock.
// Ими пользуются бинды niri. Второй экземпляр шелла сюда же и упирается — и выходит.
// Безопасность: сокет 0600, говорим только с процессами своего пользователя (SO_PEERCRED),
// строка не длиннее 4 КБ и ждём её не дольше 2 с — зависший клиент не заткнёт шелл.

use crate::app::{Modal, Msg, SKind};
use crate::config::Settings;
use calloop::channel::Sender;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::io::AsRawFd;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

pub fn path() -> PathBuf {
    // SAFETY: getuid takes no arguments and cannot fail.
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| format!("/run/user/{}", unsafe { libc::getuid() }));
    PathBuf::from(dir).join("neri-shell.sock")
}

/// команда шеллу; true — шелл её принял (ответил). Ответа ждём не дольше 5 с: зависший шелл
/// не должен вешать установщик и `neri update`
pub fn send(cmd: &str) -> bool {
    match UnixStream::connect(path()) {
        Ok(mut s) => {
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
            let _ = s.set_write_timeout(Some(std::time::Duration::from_secs(5)));
            if writeln!(s, "{cmd}").is_err() {
                return false;
            }
            let mut r = String::new();
            BufReader::new(s).read_line(&mut r).map(|n| n > 0).unwrap_or(false)
        }
        Err(_) => false,
    }
}

pub fn serve(tx: Sender<Msg>) {
    let p = path();
    if UnixStream::connect(&p).is_ok() {
        eprintln!("{}", crate::tf!("neri-shell уже запущен", "neri-shell is already running", "neri-shell já está em execução"));
        std::process::exit(0);
    }
    crate::config::rm_file(&p);
    let Ok(l) = UnixListener::bind(&p) else {
        eprintln!("{}", crate::tf!("ipc: не создать {}", "ipc: cannot create {}", "ipc: não foi possível criar {}", p.display()));
        return;
    };
    crate::config::chmod(&p, 0o600);
    std::thread::Builder::new()
        .name("ipc".into())
        .spawn(move || {
            for s in l.incoming().flatten() {
                if !same_user(&s) {
                    continue;
                }
                let Some(line) = read_command(&s, std::time::Duration::from_secs(2)) else { continue };
                let _ = s.set_read_timeout(None); // ignore-ok: the socket is closed right after the answer
                let line = line.trim();
                if !line.is_empty() {
                    let _ = tx.send(Msg::Ipc(line.to_string()));
                }
                let _ = (&s).write_all(b"ok\n");
            }
        })
        .ok();
}

/// One command line from a client, within ONE deadline for the whole line (not per read) and at most 4096 bytes: a client that
/// sends a byte every 1.9 s would otherwise hold the only IPC thread for hours. None: too slow, error, or not text.
fn read_command(s: &UnixStream, within: std::time::Duration) -> Option<String> {
    let deadline = std::time::Instant::now() + within;
    let mut raw = Vec::with_capacity(128);
    let mut buf = [0u8; 256];
    while raw.len() < 4096 {
        let left = deadline.checked_duration_since(std::time::Instant::now())?;
        s.set_read_timeout(Some(left)).ok()?;
        match (&*s).read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let take = n.min(4096 - raw.len());
                raw.extend_from_slice(&buf[..take]);
                if raw.contains(&b'\n') {
                    break;
                }
            }
            Err(_) => return None,
        }
    }
    Some(String::from_utf8_lossy(&raw).into_owned())
}

/// `screenshot [area|window|screen] [seconds]` into the program's arguments; flags and junk are refused
/// (the text comes from the socket and goes to a program's command line)
fn screenshot_argv(cmd: &str) -> Option<Vec<String>> {
    let mut w = cmd.split_whitespace().skip(1);
    let mode = w.next().unwrap_or("area");
    if !matches!(mode, "area" | "window" | "screen") {
        return None;
    }
    let mut a = vec!["neri-shot".to_string(), mode.to_string()];
    if let Some(d) = w.next() {
        let secs: u32 = d.parse().ok()?;
        a.extend(["--delay".to_string(), secs.to_string()]);
    }
    if w.next().is_some() {
        return None;
    }
    Some(a)
}

/// the commands a LOCKED screen still takes: none of them opens a window, runs a program or changes what the person set
fn locked_ok(cmd: &str) -> bool {
    let word = cmd.split_whitespace().next().unwrap_or("");
    matches!(word, "ping" | "lock" | "restart" | "quit" | "reload" | "profile" | "night" | "caffeine" | "media") || matches!(word, "t:lockinfo" | "t:lq" | "t:close" | "t:type" | "t:clearnotifs" | "t:island" | "t:zones")
}

/// собеседник — процесс того же пользователя
fn same_user(s: &UnixStream) -> bool {
    let mut cred = libc::ucred { pid: 0, uid: u32::MAX, gid: 0 };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: getsockopt пишет не больше len байт в cred
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, &mut cred as *mut _ as *mut libc::c_void, &mut len) };
    // SAFETY: SO_PEERCRED writes a ucred into `cred`, and at most `len` bytes (the size of ucred, passed by pointer and updated); the descriptor is the connected socket `s`.
    r == 0 && cred.uid == unsafe { libc::getuid() }
}

impl crate::app::App {
    // ── команды (IPC) ───────────────────────────────────────────────────────
    pub fn ipc(&mut self, cmd: &str) {
        // K-18 (F-49): a locked screen takes no commands that open windows, run programs or change settings: whoever can write to the
        // socket (any process of this user) must not use the shell behind the lock. The safe ones (ping, lock again, restart, reload,
        // power profile, night light, media keys, the test driver) still work: updates and the media keys need them
        if self.st.locked && !locked_ok(cmd.trim()) {
            eprintln!("neri: the screen is locked: the command «{}» was not run", cmd.trim().chars().take(40).collect::<String>());
            return;
        }
        match cmd.trim() {
            "launcher" => self.toggle_modal(Modal::Launcher, false),
            "list" => self.toggle_list(false),
            c if c.starts_with("switcher ") => self.switcher_cmd(c["switcher ".len()..].trim()),
            "cheat" => self.toggle_modal(Modal::Cheat, false),
            "colour" => self.toggle_modal(Modal::Colour, false),
            "games" => self.toggle_modal(Modal::Games, false),
            "gallery" => self.toggle_modal(Modal::Gallery, false),
            c if c.starts_with("dock ") => {
                let mut w = c["dock ".len()..].split_whitespace();
                if let Some(n) = w.next().and_then(|n| n.parse::<usize>().ok()) {
                    self.dock_nth(n, w.next() == Some("new"));
                }
            }
            c if c.starts_with("launcher ") => self.launcher_with(c["launcher ".len()..].trim()),
            "night" => self.night_toggle(),
            c if c.starts_with("night ") => self.night_cmd(c["night ".len()..].trim()),
            "caffeine" => self.caffeine_toggle(),
            c if c.starts_with("caffeine ") => self.caffeine_cmd(c["caffeine ".len()..].trim()),
            "clipboard" => self.clip_summon(),
            "power" => self.toggle_modal(Modal::Power, false),
            "settings" => self.toggle_modal(Modal::Settings, false),
            "displays" => self.open_display_modes(),
            "undo" => self.desktop_undo(),
            c if c.starts_with("launch ") => {
                let mut w = c["launch ".len()..].split_whitespace();
                if let Some(id) = w.next() {
                    self.launch_by_id(id, w.next());
                }
            }
            c if c.starts_with("undo ") => self.journal_undo(c["undo ".len()..].trim().parse().ok()),
            "kbd-repaint" => {
                // the keyboard lost its colour (a resume, a restarted daemon): send it again
                self.kbd_color.forget();
                crate::kbdcolor::reapply();
            }
            "notif dismiss" => self.notif_key_dismiss(),
            c if c == "notif snooze" || c.starts_with("notif snooze ") => self.notif_key_snooze(c["notif snooze".len()..].trim().parse().unwrap_or(10)),
            "notif open" => self.notif_key_open(),
            "notif expand" => self.pill_expand_toggle(),
            "notif clear" => self.notif_clear_all(),
            c if c.starts_with("display ") => self.display_mode(c["display ".len()..].trim()),
            "walls" => self.walls_open(false),
            "welcome" => self.welcome_open("hello"),
            c if c.starts_with("welcome ") => self.welcome_open(c["welcome ".len()..].trim()),
            "lock" => self.lock_now(),
            "bar" => self.toggle_bar(),
            "stacking" => {
                let on = !self.st.niri.stacking;
                self.st.niri.set_stacking(on);
                self.st.set.stacking = on;
                // фокус за мышью есть только в ленте (keys::kdl)
                crate::keys::write(&self.st.set);
                self.sync_titles();
                self.dirty_all();
            }
            // режим «стол» на рабочем столе в фокусе: стол ↔ лента (безымянный получает имя «Desk N»)
            "deskmode" => self.desk_mode_toggle(),
            // меню «пуск» панели задач (там, где она есть); без панели — список программ лаунчера
            "start" => {
                let out = self.focus_out();
                if self.find_on(&SKind::Taskbar, &out).is_some() {
                    if self.st.popup_is("start") {
                        self.close_popup();
                    } else {
                        self.start_toggle(&out);
                    }
                } else {
                    self.toggle_list(false);
                }
            }
            "tbwalk next" => self.taskbar_walk(1),
            "tbwalk prev" => self.taskbar_walk(-1),
            c if c.starts_with("snap ") => self.snap_key(c["snap ".len()..].trim()),
            "minimize" => {
                if let Some(id) = self.st.niri.focused_win().map(|w| w.id) {
                    self.st.niri.minimize(id);
                }
            }
            "restore" => self.st.niri.restore_last(),
            "edit" => {
                self.close_all();
                self.set_editing(!self.st.editing);
            }
            "reload" => {
                self.st.set = Settings::load();
                self.st.apps = crate::icons::load_apps();
                self.settings_changed();
                self.sync_dicons();
            }
            "quit" => self.quit = true,
            // «жив ли шелл» для install.sh и deploy.sh: ответ сокета, ничего не делает
            "ping" => {}
            "restart" => self.restart = true,
            // тестовый вход (testdrive.rs): работает только с NERI_TEST_IPC=1
            c if c.starts_with("t:") => self.test_cmd(&c[2..]),
            c if self.update_ipc(c) => {}
            // медиаклавиши и бар: команда показанному плееру; player — другой плеер (#24)
            c if c.starts_with("media ") => match c[6..].trim() {
                "player" => self.media_step(1),
                a @ ("play-pause" | "play" | "pause" | "stop" | "next" | "previous") => self.media_ctl(a),
                _ => {}
            },
            c if c.starts_with("settings ") => self.open_settings_tab(c[9..].trim()),
            // снимает отдельная программа: второй запуск закрывает открытый оверлей (neri-shot)
            c if c == "screenshot" || c.starts_with("screenshot ") => {
                if self.st.locked {
                    return;
                }
                if !crate::proc::have("neri-shot") {
                    self.toast_note("скриншоты не установлены", "модуль neri-shot ставится из первой настройки: neri setup");
                    return;
                }
                let Some(a) = screenshot_argv(c) else {
                    eprintln!("neri: screenshot: unknown mode or delay, nothing run");
                    return;
                };
                self.close_all();
                crate::app::App::spawn(&a);
            }
            // следующий профиль питания (для хоткея)
            "profile" => self.prof_step(1),
            c if c.starts_with("popup ") => {
                let kind = crate::popups::KINDS.iter().copied().find(|k| *k == &c[6..]).unwrap_or("sys");
                // из терминала или хоткея: у правого (бокового — у нижнего) конца бара
                let out = self.focus_out();
                let (ow, oh) = self.output_size(&out);
                let side = crate::bar::geo(&self.st.set, if crate::bar::vert(&self.st.set) { oh } else { ow }).1;
                self.open_popup(kind, &out, (ow - side - 260, oh - side - 260));
            }
            // свои обои: путь; без пути — пиксельные из палитры
            c if c == "wallpaper" || c.starts_with("wallpaper ") => self.set_wall(&c["wallpaper".len()..]),
            c if c == "curtain" || c.starts_with("curtain ") => self.curtain_cmd(&c["curtain".len()..]),
            "cast-hide" => self.cast_pick(),
            _ => {}
        }
    }

    /// настройки на вкладке (`neri open settings:keys`, карточка обновления)
    pub fn open_settings_tab(&mut self, tab: &str) {
        let Some(t) = crate::settings::find(tab).map(|x| x.id) else { return };
        self.st.stab = t;
        if self.st.modal != Some(Modal::Settings) {
            self.toggle_modal(Modal::Settings, false);
        } else {
            self.tab_probe();
        }
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod locked_tests {
    use super::locked_ok;

    #[test]
    fn a_locked_screen_takes_only_the_harmless_commands() {
        for ok in ["ping", "lock", "restart", "quit", "reload", "profile", "night", "night off", "caffeine 30", "media play-pause", "t:lockinfo", "t:type abc", "t:zones modal"] {
            assert!(locked_ok(ok), "{ok}");
        }
        for no in ["t:click modal Act", "t:nav activate", "t:slider glass 0.1", "launcher", "launcher rm -rf", "switcher next", "settings", "settings keys", "power", "clipboard", "wallpaper /x.png", "curtain on", "popup net", "displays", "display mirror", "edit", "walls", "welcome", "notif clear", "undo", "dock 1", "screenshot", "cast-hide", "bar", "stacking", "minimize", "gallery", "cheat", "games", "colour", ""] {
            assert!(!locked_ok(no), "{no}");
        }
    }
}

#[cfg(test)]
mod wire_tests {
    use super::{read_command, screenshot_argv};
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    #[test]
    fn screenshot_validates_mode_and_delay() {
        assert_eq!(screenshot_argv("screenshot"), Some(vec!["neri-shot".into(), "area".into()]));
        assert_eq!(screenshot_argv("screenshot window 3"), Some(vec!["neri-shot".into(), "window".into(), "--delay".into(), "3".into()]));
        assert_eq!(screenshot_argv("screenshot --evil"), None);
        assert_eq!(screenshot_argv("screenshot area --bad"), None);
        assert_eq!(screenshot_argv("screenshot area -1"), None);
        assert_eq!(screenshot_argv("screenshot area 1 extra"), None);
    }

    #[test]
    fn a_command_is_one_line_within_one_deadline_and_one_page() {
        // a normal line
        let (a, mut b) = UnixStream::pair().unwrap();
        b.write_all(b"ping\n").unwrap();
        assert_eq!(read_command(&a, Duration::from_secs(1)).as_deref(), Some("ping\n"));
        // a client that never finishes: the deadline is for the whole line, a slow drip does not extend it
        let (a, b) = UnixStream::pair().unwrap();
        let drip = std::thread::spawn(move || {
            let mut b = b;
            for _ in 0..20 {
                if b.write_all(b"x").is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        let t0 = Instant::now();
        assert_eq!(read_command(&a, Duration::from_millis(400)), None, "too slow: refused");
        assert!(t0.elapsed() < Duration::from_millis(900), "gave up at the deadline, not after the drip ended ({:?})", t0.elapsed());
        drop(a);
        let _ = drip.join();
        // an endless line stops at 4096 bytes
        let (a, mut b) = UnixStream::pair().unwrap();
        let w = std::thread::spawn(move || {
            let _ = b.write_all(&vec![b'y'; 20000]);
        });
        let got = read_command(&a, Duration::from_secs(1)).unwrap();
        assert!(got.len() <= 4096, "{}", got.len());
        drop(a);
        let _ = w.join();
    }
}
