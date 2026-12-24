// Агент polkit: своё окно пароля вместо чужого Qt/GTK-диалога; то же окно спрашивает пароль
// зашифрованного диска.
// Агент живёт на системной шине (org.freedesktop.PolicyKit1.AuthenticationAgent) для нашего
// сеанса; пароль проверяет polkit-agent-helper-1 (сокет /run/polkit/agent-helper.socket,
// а на старых polkit — setuid-помощник). Нить на каждый запрос — только пока он идёт.

use crate::app::{Act, App, Msg, Ui};
use calloop::channel::Sender;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use std::collections::HashMap;
use neri_px::font::PX;
use neri_px::gfx::{BoxStyle, R};
use neri_px::ui::{Cur, Field, Tone};
use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedValue, Value};

pub const SIZE: (i32, i32) = (446, 248);

/// the dialog's size in the look in use: the Orbit one has the header row, the type scale and the room for the shadow
pub fn size(look: &neri_px::look::Look) -> (i32, i32) {
    if look.id == neri_px::look::LookId::Orbit { (446, 284) } else { SIZE }
}
const PATH: &str = "/org/neri/PolkitAgent";
pub const SOCKET: &str = "/run/polkit/agent-helper.socket";
pub const HELPERS: &[&str] = &["/usr/lib/polkit-1/polkit-agent-helper-1", "/usr/libexec/polkit-agent-helper-1", "/usr/lib/policykit-1/polkit-agent-helper-1", "/usr/libexec/polkit-1/polkit-agent-helper-1"];

/// помощник polkit: сначала setuid-обёртка NixOS (/run/wrappers/bin — копия из PATH без setuid
/// пароль не проверит), потом пути дистрибутивов, потом PATH (#1)
pub fn helper() -> Option<std::path::PathBuf> {
    let wrap = std::path::Path::new("/run/wrappers/bin/polkit-agent-helper-1");
    if wrap.exists() {
        return Some(wrap.to_path_buf());
    }
    HELPERS.iter().map(std::path::PathBuf::from).find(|p| p.exists()).or_else(|| neri_px::paths::find_exe("polkit-agent-helper-1"))
}
const TRIES: u32 = 3;

/// what a cancel needs to reach a request that is NOT waiting for a password right now (it is connecting, or waiting for the helper's next line):
/// a flag the request thread checks, and a hook that closes the helper's socket or kills the helper so its blocking read ends at once
type Abort = Box<dyn FnOnce() + Send>;

#[derive(Clone, Default)]
struct Ctl {
    cancelled: Arc<AtomicBool>,
    abort: Arc<Mutex<Option<Abort>>>,
}

impl Ctl {
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(f) = self.abort.lock().unwrap_or_else(|e| e.into_inner()).take() {
            f();
        }
    }
    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
    fn set_abort(&self, f: Abort) {
        *self.abort.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
        // a cancel that came before the hook was set still has to act
        if self.is_cancelled() {
            if let Some(f) = self.abort.lock().unwrap_or_else(|e| e.into_inner()).take() {
                f();
            }
        }
    }
}

/// ответы окна нитям запросов: cookie → пароль (None — отмена) и средства прерывания
static REPLY: Mutex<Vec<Pending>> = Mutex::new(Vec::new());

/// one request: its cookie, where the window's answer goes, and how to cancel it
type Pending = (String, mpsc::Sender<Option<String>>, Ctl);

pub enum Ev {
    Begin { cookie: String, message: String, action: String, user: String },
    Prompt { cookie: String, prompt: String, echo: bool },
    Info { cookie: String, text: String },
    Fail { cookie: String },
    End { cookie: String },
}

pub struct Req {
    pub cookie: String,
    pub message: String,
    pub action: String,
    pub user: String,
    pub prompt: String,
    pub echo: bool,
    pub info: String,
    pub fails: u32,
    /// пароль ушёл помощнику, ждём ответа
    pub busy: bool,
    pub field: Field,
    pub shake: Option<Instant>,
    /// не polkit, а зашифрованный диск: устройство
    pub unlock: Option<String>,
    /// пока запрос жив, процесс не перезапускается
    pub _guard: crate::reload::Busy,
}

/// для `shot`
pub fn mock() -> Vec<Req> {
    vec![Req { cookie: "1".into(), message: "Authentication is required to install software".into(), action: "org.freedesktop.packagekit.package-install".into(), user: "user".into(), prompt: String::new(), echo: false, info: String::new(), fails: 1, busy: false, field: Field::default(), shake: None, unlock: None, _guard: crate::reload::Busy::take() }]
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum PkError {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    Cancelled(String),
}

struct Agent {
    tx: Sender<Msg>,
}

fn user_name(uid: u32) -> Option<String> {
    neri_px::paths::user_name_of(uid).map(|n| n.to_string_lossy().into_owned())
}

/// за кого входить: сам пользователь, если он в списке, иначе первый (обычно root)
fn pick(ids: &[(String, HashMap<String, OwnedValue>)]) -> Option<String> {
    // SAFETY: getuid takes no arguments and cannot fail.
    let me = unsafe { libc::getuid() };
    let uids: Vec<u32> = ids
        .iter()
        .filter(|(k, _)| k == "unix-user")
        .filter_map(|(_, d)| match d.get("uid").map(|v| &**v) {
            Some(Value::U32(u)) => Some(*u),
            Some(Value::I32(u)) => Some(*u as u32),
            _ => None,
        })
        .collect();
    let uid = if uids.contains(&me) { me } else { *uids.first()? };
    user_name(uid)
}

enum Out {
    Ok,
    /// the password was wrong (PAM said FAILURE): "wrong ×N", and another try
    Bad,
    Cancel,
    /// the check itself could not run (no helper, no connection, the helper ended without an answer): says so, counts nothing as a wrong
    /// password and is not repeated (K-18, F-55: it used to read "wrong ×3" for a missing helper)
    Broken(String),
}

fn lost() -> String {
    crate::tf!("проверка пароля оборвалась: помощник polkit не ответил", "the password check broke off: the polkit helper did not answer", "a verificação da senha foi interrompida: o auxiliar do polkit não respondeu")
}

/// один заход PAM через помощника: строки PAM_* туда-сюда до SUCCESS/FAILURE
fn session(user: &str, cookie: &str, tx: &Sender<Msg>, rx: &mpsc::Receiver<Option<String>>, ctl: &Ctl) -> Out {
    session_with(SOCKET, helper(), user, cookie, tx, rx, ctl)
}

/// the same, with the helper's socket and program given (tests use fake ones)
fn session_with(socket: &str, helper: Option<std::path::PathBuf>, user: &str, cookie: &str, tx: &Sender<Msg>, rx: &mpsc::Receiver<Option<String>>, ctl: &Ctl) -> Out {
    if ctl.is_cancelled() {
        return Out::Cancel;
    }
    let (mut w, r): (Box<dyn Write>, Box<dyn std::io::Read>) = if let Ok(s) = std::os::unix::net::UnixStream::connect(socket) {
        let Ok(s2) = s.try_clone() else { return Out::Broken(lost()) };
        if let Ok(kill) = s.try_clone() {
            ctl.set_abort(Box::new(move || {
                let _ = kill.shutdown(std::net::Shutdown::Both);
            }));
        }
        let mut w: Box<dyn Write> = Box::new(s);
        if writeln!(w, "{user}\n{cookie}").is_err() {
            return Out::Broken(lost());
        }
        (w, Box::new(s2))
    } else {
        let Some(h) = helper else { return Out::Broken(crate::tf!("не найден помощник проверки пароля (polkit-agent-helper-1): установите polkit", "the password check program (polkit-agent-helper-1) was not found: install polkit", "o programa de verificação da senha (polkit-agent-helper-1) não foi encontrado: instale o polkit")) };
        let Ok(mut ch) = std::process::Command::new(h).arg(user).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn() else { return Out::Broken(crate::tf!("не удалось запустить помощник проверки пароля (polkit-agent-helper-1)", "could not start the password check program (polkit-agent-helper-1)", "não foi possível iniciar o programa de verificação da senha (polkit-agent-helper-1)")) };
        let (Some(mut i), Some(o)) = (ch.stdin.take(), ch.stdout.take()) else { return Out::Broken(lost()) };
        if writeln!(i, "{cookie}").is_err() {
            return Out::Broken(lost());
        }
        // a cancel kills the helper (until it has been waited for: the pid is then free for someone else)
        let pid = ch.id() as i32;
        let done = Arc::new(AtomicBool::new(false));
        let done_abort = done.clone();
        ctl.set_abort(Box::new(move || {
            if !done_abort.load(Ordering::SeqCst) && pid > 0 {
                // SAFETY: the pid is our own child, not yet waited for (`done` says so)
                unsafe { libc::kill(pid, libc::SIGKILL) };
            }
        }));
        // помощник сам выйдет, когда закроем ему вход; ждём его в фоне, чтобы не было зомби
        std::thread::spawn(move || {
            let _ = ch.wait();
            done.store(true, Ordering::SeqCst);
        });
        (Box::new(i), Box::new(o))
    };
    let send = |e: Ev| {
        let _ = tx.send(Msg::Auth(e));
    };
    for line in BufReader::new(r).lines() {
        if ctl.is_cancelled() {
            return Out::Cancel;
        }
        let Ok(line) = line else { break };
        let line = line.trim_end();
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim().to_string();
        match head {
            "PAM_PROMPT_ECHO_OFF" | "PAM_PROMPT_ECHO_ON" => {
                send(Ev::Prompt { cookie: cookie.into(), prompt: rest, echo: head.ends_with("ON") });
                match rx.recv() {
                    Ok(Some(mut p)) => {
                        if ctl.is_cancelled() {
                            neri_px::ui::wipe(&mut p);
                            return Out::Cancel;
                        }
                        let ok = writeln!(w, "{p}").and_then(|_| w.flush()).is_ok();
                        neri_px::ui::wipe(&mut p);
                        if !ok {
                            return if ctl.is_cancelled() { Out::Cancel } else { Out::Broken(lost()) };
                        }
                    }
                    _ => return Out::Cancel,
                }
            }
            "PAM_ERROR_MSG" | "PAM_TEXT_INFO" => send(Ev::Info { cookie: cookie.into(), text: rest }),
            "SUCCESS" => return Out::Ok,
            "FAILURE" => return Out::Bad,
            _ => {}
        }
    }
    // a cancel closed the connection on purpose; otherwise the helper closed it without SUCCESS or FAILURE: not a wrong password
    if ctl.is_cancelled() {
        return Out::Cancel;
    }
    Out::Broken(lost())
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(&self, #[zbus(header)] hdr: zbus::message::Header<'_>, #[zbus(connection)] conn: &zbus::Connection, action_id: String, message: String, _icon_name: String, _details: HashMap<String, String>, cookie: String, identities: Vec<(String, HashMap<String, OwnedValue>)>) -> Result<(), PkError> {
        // окно пароля открывает только сам polkitd: чужой процесс на шине не нарисует «фишинг»
        if !from_polkit(&hdr, conn).await {
            return Err(PkError::Failed("not polkitd".into()));
        }
        let Some(user) = pick(&identities) else { return Err(PkError::Failed("no unix-user identity".into())) };
        let (ptx, prx) = mpsc::channel();
        let ctl = Ctl::default();
        REPLY.lock().unwrap_or_else(|e| e.into_inner()).push((cookie.clone(), ptx, ctl.clone()));
        let (done_tx, done_rx) = async_channel::bounded::<Result<(), PkError>>(1);
        let tx = self.tx.clone();
        let _ = tx.send(Msg::Auth(Ev::Begin { cookie: cookie.clone(), message, action: action_id, user: user.clone() }));
        std::thread::spawn(move || {
            let mut res = Err(PkError::Failed("authentication failed".into()));
            for _ in 0..TRIES {
                match session(&user, &cookie, &tx, &prx, &ctl) {
                    Out::Ok => {
                        res = Ok(());
                        break;
                    }
                    Out::Bad => {
                        let _ = tx.send(Msg::Auth(Ev::Fail { cookie: cookie.clone() }));
                    }
                    Out::Cancel => {
                        res = Err(PkError::Cancelled("cancelled".into()));
                        break;
                    }
                    // the check could not run: say why in the dialog (not "wrong ×N") and stop: repeating a broken helper helps nobody
                    Out::Broken(why) => {
                        let _ = tx.send(Msg::Auth(Ev::Info { cookie: cookie.clone(), text: why.clone() }));
                        res = Err(PkError::Failed(why));
                        // a moment on screen: End closes the dialog at once
                        std::thread::sleep(std::time::Duration::from_secs(4));
                        break;
                    }
                }
            }
            REPLY.lock().unwrap_or_else(|e| e.into_inner()).retain(|(c, _, _)| *c != cookie);
            let _ = tx.send(Msg::Auth(Ev::End { cookie }));
            let _ = done_tx.send_blocking(res);
        });
        done_rx.recv().await.unwrap_or(Err(PkError::Cancelled("agent stopped".into())))
    }

    async fn cancel_authentication(&self, #[zbus(header)] hdr: zbus::message::Header<'_>, #[zbus(connection)] conn: &zbus::Connection, cookie: String) {
        if from_polkit(&hdr, conn).await {
            reply(&cookie, None);
        }
    }
}

/// вызов пришёл от владельца имени org.freedesktop.PolicyKit1
async fn from_polkit(hdr: &zbus::message::Header<'_>, conn: &zbus::Connection) -> bool {
    let Some(sender) = hdr.sender() else { return false };
    let Ok(dbus) = zbus::fdo::DBusProxy::new(conn).await else { return false };
    let Ok(name) = zbus::names::BusName::try_from("org.freedesktop.PolicyKit1") else { return false };
    dbus.get_name_owner(name).await.map(|o| o.as_str() == sender.as_str()).unwrap_or(false)
}

/// пароль (или None — отмена) нити запроса
pub fn reply(cookie: &str, pass: Option<String>) {
    if let Some((_, s, ctl)) = REPLY.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(c, _, _)| c == cookie) {
        // a cancel also reaches a request that is not waiting for a password right now
        if pass.is_none() {
            ctl.cancel();
        }
        let _ = s.send(pass);
    }
}

fn session_id(c: &Connection) -> Option<String> {
    if let Ok(id) = std::env::var("XDG_SESSION_ID") {
        if !id.is_empty() {
            return Some(id);
        }
    }
    // шелл запущен из niri.service, вне области сеанса: берём графический сеанс пользователя
    let p = zbus::blocking::Proxy::new(c, "org.freedesktop.login1", "/org/freedesktop/login1/user/self", "org.freedesktop.login1.User").ok()?;
    p.get_property::<(String, zbus::zvariant::OwnedObjectPath)>("Display").ok().map(|d| d.0).filter(|s| !s.is_empty())
}

/// зарегистрироваться агентом сеанса; если агент уже есть (чужой) — уступаем ему
pub fn spawn(tx: Sender<Msg>) {
    std::thread::Builder::new()
        .name("polkit".into())
        .spawn(move || {
            let Ok(c) = Connection::system() else { return };
            let Some(sid) = session_id(&c) else { return };
            if c.object_server().at(PATH, Agent { tx }).is_err() {
                return;
            }
            let locale = std::env::var("LANG").unwrap_or_else(|_| "en_US.UTF-8".into());
            // агент может быть ещё занят: прежний шелл уходит при обновлении, чужой агент — при смене настроек
            for attempt in 0..12 {
                let mut d: HashMap<&str, Value> = HashMap::new();
                d.insert("session-id", Value::from(sid.as_str()));
                let r = c.call_method(Some("org.freedesktop.PolicyKit1"), "/org/freedesktop/PolicyKit1/Authority", Some("org.freedesktop.PolicyKit1.Authority"), "RegisterAuthenticationAgent", &(("unix-session", d), locale.as_str(), PATH));
                match r {
                    // соединение держит объект агента на шине: живёт, пока жив процесс
                    Ok(_) => {
                        std::mem::forget(c);
                        return;
                    }
                    Err(e) if attempt == 11 => eprintln!("{}", crate::tf!("polkit: агент не зарегистрирован: {e}", "polkit: agent not registered: {e}", "polkit: agente não registrado: {e}")),
                    Err(_) => std::thread::sleep(std::time::Duration::from_secs(5)),
                }
            }
        })
        .ok();
}

/// the dialog in the Orbit look: the glass plate of the tokens, a 32 px lock tile with the title, the message and the action in the type scale,
/// the user, the field, the status line and two buttons. Same functions as the old dialog: field, cancel, ok, the shake of a wrong password
fn draw_orbit(ui: &mut Ui, look: &neri_px::look::Look, auth: &[Req], w: i32, h: i32) {
    use neri_px::{tokens::ty, vicon};
    let t = ui.t;
    let tk = &look.tokens;
    let Some(r) = auth.first() else { return };
    let mut fr = R::new(6, 6, w - 18, h - 18);
    if let Some(s) = r.shake {
        let ms = s.elapsed().as_secs_f32() * 1000.0;
        if ms < neri_px::motion::shake_total_ms() {
            fr.x += (neri_px::motion::shake_dx(ms) * 0.5).round() as i32;
            ui.anim = true;
        }
    }
    let p = tk.plate(neri_px::tokens::Plate::PopupSolid);
    ui.cv.glass(fr, p.radius, p.fill, p.border, tk.border.highlight, 6);
    ui.zone(fr, <Act as neri_px::ui::Action>::block(), Cur::Default);
    let (x, iw) = (fr.x + 16, fr.w - 32);
    let (small, body, title) = (neri_px::font::px(ty::SMALL as u16), neri_px::font::px(ty::BODY as u16), neri_px::font::px(ty::TITLE as u16));
    // header: the tile, the title, how many more wait
    let tile = R::new(x, fr.y + 16, 32, 32);
    ui.cv.rounded(tile, tk.radii.sm, tk.roles.accent.alpha(0.16));
    let g = vicon::centre(32, 16);
    ui.cv.icon_px("lock", tile.x + g, tile.y + g, 16, tk.roles.accent);
    ui.text_in(title, R::new(tile.right() + 12, tile.y, iw - 44, 32), "нужен пароль", t.text_hi);
    if auth.len() > 1 {
        let more = crate::tf!("ещё {}", "{} more", "mais {}", auth.len() - 1);
        ui.text_right(small, R::new(x, tile.y, iw, 32), &more, tk.roles.text_sub);
    }
    // the message polkit gives is already in the session's language: not translated
    ui.cv.text_wrap(ui.f, body, R::new(x, tile.bottom() + 12, iw, 40), &r.message, t.text_hi, 2);
    ui.cv.text_in(ui.f, small, R::new(x, tile.bottom() + 56, iw, 16), &r.action, tk.roles.text_sub);
    let uy = tile.bottom() + 80;
    ui.cv.icon_px("user", x, uy + 1, 14, tk.roles.text_sub);
    ui.cv.text_in(ui.f, body, R::new(x + 22, uy, iw - 22, 16), &r.user, t.text);
    let fl = R::new(x, uy + 24, iw, 32);
    let ph = if r.prompt.is_empty() || r.prompt.to_lowercase().starts_with("password") { "пароль" } else { r.prompt.as_str() };
    ui.field(fl, &r.field, ph, !r.busy, !r.echo, Act::AuthField);
    let (status, sc) = if r.busy {
        ("проверяю…".to_string(), tk.roles.text_sub)
    } else if !r.info.is_empty() {
        (r.info.clone(), tk.roles.warning)
    } else if r.fails > 0 {
        (crate::tf!("неверно ×{}", "wrong ×{}", "incorreta ×{}", r.fails), t.err)
    } else {
        ("enter — подтвердить".to_string(), tk.roles.text_sub)
    };
    ui.text_in(small, R::new(x, fl.bottom() + 6, iw, 16), &status, sc);
    let by = fr.bottom() - 16 - size_btn();
    ui.button(R::new(fr.right() - 16 - 220, by, 104, size_btn()), "отмена", "close", Tone::Plain, false, true, Act::AuthCancel);
    ui.button(R::new(fr.right() - 16 - 104, by, 104, size_btn()), "ок", "check", Tone::Primary, false, !r.busy, Act::AuthOk);
    ui.zone(fl, Act::AuthField, Cur::Text);
}

fn size_btn() -> i32 {
    neri_px::tokens::size::BUTTON_H
}

pub fn draw(ui: &mut Ui, look: &neri_px::look::Look, auth: &[Req], w: i32, h: i32) {
    if look.id == neri_px::look::LookId::Orbit {
        return draw_orbit(ui, look, auth, w, h);
    }
    let t = ui.t;
    let Some(r) = auth.first() else { return };
    let mut fr = R::new(0, 0, w - 6, h - 6);
    if let Some(s) = r.shake {
        let e = s.elapsed().as_millis() as i32;
        if e < 420 {
            fr.x += [6, -6, 4, -4, 2, -2, 0][(e / 60) as usize % 7];
            ui.anim = true;
        }
    }
    ui.frame(fr, true);
    let more = if auth.len() > 1 { crate::tf!("ещё {}", "{} more", "mais {}", auth.len() - 1) } else { String::new() };
    ui.header(R::new(fr.x + 1, 1, fr.w - 2, 30), "lock", "нужен пароль", &more);
    let x = fr.x + 16;
    let iw = fr.w - 32;
    // сообщение polkit уже на языке сеанса: не переводим
    ui.cv.text_wrap(ui.f, PX, R::new(x, 42, iw, 40), &r.message, t.text, 2);
    ui.cv.text_in(ui.f, PX, R::new(x, 84, iw, 18), &r.action, t.text_faint);
    ui.cv.icon("user", x, 112, 2, t.red);
    ui.cv.text_in(ui.f, PX, R::new(x + 22, 108, iw - 22, 20), &r.user, t.text);
    let fl = R::new(x, 134, iw, 32);
    ui.cv.pxbox(R::new(fl.x - 4, fl.y - 4, fl.w + 8, fl.h + 8), &BoxStyle::new(t.glass_panel(), t.border));
    let ph = if r.prompt.is_empty() || r.prompt.to_lowercase().starts_with("password") { "пароль" } else { r.prompt.as_str() };
    ui.field(fl, &r.field, ph, !r.busy, !r.echo, Act::AuthField);
    let (status, sc) = if r.busy {
        ("проверяю…".to_string(), t.text_faint)
    } else if !r.info.is_empty() {
        (r.info.clone(), t.ember)
    } else if r.fails > 0 {
        (crate::tf!("неверно ×{}", "wrong ×{}", "incorreta ×{}", r.fails), t.ember)
    } else {
        ("enter — подтвердить".to_string(), t.text_faint)
    };
    ui.text_in(PX, R::new(x, 176, iw, 20), &status, sc);
    let by = fr.h - 40;
    ui.button(R::new(fr.x + fr.w - 16 - 220, by, 104, 28), "отмена", "close", Tone::Plain, false, true, Act::AuthCancel);
    ui.button(R::new(fr.x + fr.w - 16 - 104, by, 104, 28), "ок", "check", Tone::Primary, false, !r.busy, Act::AuthOk);
    ui.zone(fl, Act::AuthField, Cur::Text);
}

impl App {
    pub fn on_auth(&mut self, e: Ev) {
        match e {
            Ev::Begin { cookie, message, action, user } => {
                self.auth.push(Req { cookie, message, action, user, prompt: String::new(), echo: false, info: String::new(), fails: 0, busy: true, field: Field::default(), shake: None, unlock: None, _guard: crate::reload::Busy::take() });
            }
            Ev::Prompt { cookie, prompt, echo } => {
                if let Some(r) = self.auth.iter_mut().find(|r| r.cookie == cookie) {
                    (r.prompt, r.echo, r.busy) = (prompt, echo, false);
                }
            }
            Ev::Info { cookie, text } => {
                if let Some(r) = self.auth.iter_mut().find(|r| r.cookie == cookie) {
                    r.info = text;
                }
            }
            Ev::Fail { cookie } => {
                if let Some(r) = self.auth.iter_mut().find(|r| r.cookie == cookie) {
                    r.fails += 1;
                    r.field.clear();
                    r.info.clear();
                    r.shake = Some(Instant::now());
                }
            }
            Ev::End { cookie } => self.auth.retain(|r| r.cookie != cookie),
        }
        self.sync_panel();
        self.dirty();
    }

    /// окно закрыли (Esc, «отмена»): отказ текущему запросу
    pub fn auth_cancel(&mut self) {
        let Some(r) = self.auth.first() else { return };
        if r.unlock.is_some() {
            self.auth.remove(0);
            self.sync_panel();
        } else {
            reply(&r.cookie, None);
        }
    }

    pub fn auth_submit(&mut self) {
        let Some(r) = self.auth.first_mut() else { return };
        if r.busy {
            return;
        }
        r.busy = true;
        r.info.clear();
        let mut p = r.field.text.clone();
        r.field.wipe();
        if let Some(dev) = r.unlock.clone() {
            let (tx, name) = (self.tx.clone(), r.message.clone());
            std::thread::spawn(move || {
                let res = crate::automount::unlock(&dev, &p);
                neri_px::ui::wipe(&mut p);
                let _ = tx.send(Msg::Unlocked(name, res));
            });
        } else {
            reply(&r.cookie, Some(p));
        }
        self.dirty();
    }

    pub fn auth_key(&mut self, e: &KeyEvent) {
        match e.keysym {
            Keysym::Return | Keysym::KP_Enter => self.auth_submit(),
            Keysym::Escape => self.auth_cancel(),
            _ => {
                let mods = self.mods;
                if let Some(r) = self.auth.first_mut() {
                    if !r.busy {
                        crate::screen::edit_field(&mut r.field, e, &mods);
                    }
                }
            }
        }
        self.dirty();
    }
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fake_helper(dir: &std::path::Path, name: &str, script: &str) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p
    }

    fn run(socket: &str, helper: Option<std::path::PathBuf>) -> Out {
        let (tx, _events) = calloop::channel::channel::<Msg>();
        let (_ptx, prx) = mpsc::channel();
        session_with(socket, helper, "nobody", "cookie", &tx, &prx, &Ctl::default())
    }

    /// a cancel (polkitd's CancelAuthentication) must end a request that is waiting for the helper, not only one that waits for a password
    #[test]
    fn a_cancel_ends_a_request_blocked_on_a_silent_helper() {
        let d = neri_px::paths::private_tmp("polkit-cancel").unwrap();
        let nosock = d.join("no.sock").to_string_lossy().to_string();
        let slow = fake_helper(&d, "slow", "read c; exec sleep 30");
        let ctl = Ctl::default();
        let c2 = ctl.clone();
        let (done_tx, done_rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (tx, _events) = calloop::channel::channel::<Msg>();
            let (_ptx, prx) = mpsc::channel();
            let out = session_with(&nosock, Some(slow), "nobody", "cookie", &tx, &prx, &c2);
            let _ = done_tx.send(matches!(out, Out::Cancel));
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        ctl.cancel();
        assert_eq!(done_rx.recv_timeout(std::time::Duration::from_secs(5)), Ok(true), "the cancel ended the wait and the result is Cancel");
        // a request cancelled before it starts does not start the helper at all
        let (tx, _events) = calloop::channel::channel::<Msg>();
        let (_ptx, prx) = mpsc::channel();
        assert!(matches!(session_with("none", None, "nobody", "cookie", &tx, &prx, &ctl), Out::Cancel));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_broken_helper_is_not_a_wrong_password() {
        let d = neri_px::paths::private_tmp("polkit-session").unwrap();
        let nosock = d.join("no.sock").to_string_lossy().to_string();
        // no helper at all: the message says what to install
        match run(&nosock, None) {
            Out::Broken(m) => assert!(m.contains("polkit"), "{m}"),
            _ => panic!("a missing helper must be Broken"),
        }
        // a helper that cannot be started
        assert!(matches!(run(&nosock, Some(d.join("does-not-exist"))), Out::Broken(_)));
        // a helper that ends without an answer
        assert!(matches!(run(&nosock, Some(fake_helper(&d, "silent", "read c; exit 0"))), Out::Broken(_)));
        // a helper that says the password was wrong: that is Bad (counted, tried again)
        assert!(matches!(run(&nosock, Some(fake_helper(&d, "no", "read c; echo FAILURE"))), Out::Bad));
        // and one that says yes
        assert!(matches!(run(&nosock, Some(fake_helper(&d, "yes", "read c; echo SUCCESS"))), Out::Ok));
        let _ = std::fs::remove_dir_all(&d);
    }
}
