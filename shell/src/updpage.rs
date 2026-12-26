// Обновления — одна страница (план UPD, шаг 3, specs/UPDATES-REBUILD.md): медуза и одна фраза сверху, одна главная кнопка,
// ниже четыре свёрнутые группы (Neri, приложения, система, прошивки), ещё ниже — «дополнительно» (канал, подписи, откат).
// Что ждёт обновления, знает отдельная программа neri-updates (PackageKit, Flatpak, fwupd): шелл запускает её в нити и
// читает её ответ, сам с менеджером пакетов не говорит — транзакция может идти минутами, а бар не должен ждать.

use crate::app::{App, Msg, SKind, State};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use neri_updates::model::{Group, Kind, UpdState};
use calloop::channel::Sender;

#[derive(Default)]
pub struct Ups {
    /// последний ответ neri-updates
    pub state: Option<UpdState>,
    pub checking: bool,
    /// neri-updates не запустился (нет программы, сломанный ответ)
    pub err: Option<String>,
    /// раскрытая группа
    pub open: Option<Group>,
    /// раскрыто «дополнительно»
    pub advanced: bool,
    /// идёт обновление приложений
    pub applying: bool,
    /// когда спрашивали в последний раз (секунды): страница не спрашивает чаще раза в десять минут
    pub asked: u64,
    /// the running update's progress (the updater writes a small file; this is the last one read): percent over the whole job and the phase
    pub progress: Option<(u8, String)>,
}

impl App {
    /// while an update runs, read the updater's progress file about every second and redraw the page when it moved; when nothing runs the bar is gone
    pub fn ups_progress_tick(&mut self) {
        let running = self.st.ups.applying;
        let now = neri_updates::progress::read().filter(|_| running).map(|p| (p.percent, p.phase));
        if now != self.st.ups.progress {
            self.st.ups.progress = now;
            if self.st.modal == Some(crate::app::Modal::Settings) && self.st.stab == "updates" {
                self.dirty(&SKind::Modal);
            }
        }
    }
}

/// the percent of the bar for a progress reading: None (no bar) when nothing is running
pub fn bar_percent(p: &Option<(u8, String)>, running: bool) -> Option<u8> {
    if !running {
        return None;
    }
    // a job that has started but has not reported yet shows an empty bar, not nothing
    Some(p.as_ref().map_or(0, |(pct, _)| *pct))
}

/// одна команда neri-updates в нити (скачать, поставить на перезапуск, отменить), потом новый ответ для страницы
pub fn run(st: &mut State, tx: Sender<Msg>, args: &'static [&'static str]) {
    if st.ups.applying {
        return;
    }
    st.ups.applying = true;
    std::thread::spawn(move || {
        // the install's own exit status: a failed job says so, it does not pass as done
        let ok = exe().is_some_and(|e| std::process::Command::new(e).args(args).stdin(std::process::Stdio::null()).status().is_ok_and(|s| s.success()));
        let _ = tx.send(Msg::UpsDone(ask(false), ok));
    });
}

/// спросить neri-updates в нити; refresh — сначала освежить списки пакетов (кнопка «проверить»)
pub fn start(st: &mut State, tx: Sender<Msg>, refresh: bool) {
    let now = neri_px::time::unix_now();
    let u = &mut st.ups;
    if u.checking || (!refresh && u.state.is_some() && now.saturating_sub(u.asked) < 600) {
        return;
    }
    u.checking = true;
    u.asked = now;
    std::thread::spawn(move || {
        let _ = tx.send(Msg::Ups(ask(refresh)));
    });
}

fn exe() -> Option<std::path::PathBuf> {
    neri_px::paths::find_exe("neri-updates")
}

/// один запуск neri-updates; его JSON — и при ошибке проверки (тогда в нём error)
fn ask(refresh: bool) -> Result<UpdState, String> {
    let Some(e) = exe() else { return Err(crate::i18n::tr("neri-updates не установлен").to_string()) };
    let mut args = vec!["check", "--json"];
    if !refresh {
        args.push("--no-refresh");
    }
    let child = std::process::Command::new(e).args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    // a check that hangs (a package manager stuck on a lock) must not leave the page «checking» forever
    let limit = if refresh { 300 } else { 90 };
    let o = match rx.recv_timeout(std::time::Duration::from_secs(limit)) {
        Ok(r) => r.map_err(|e| e.to_string())?,
        Err(_) => {
            // SAFETY: SIGKILL to the neri-updates process started just above
            unsafe { libc::kill(pid as i32, libc::SIGKILL) };
            return Err(crate::i18n::tr("проверка не ответила вовремя: попробуй ещё раз").to_string());
        }
    };
    serde_json::from_slice(&o.stdout).map_err(|e| e.to_string())
}

/// обновить приложения (Flatpak) в нити; итог — новой проверкой
pub fn apply_apps(st: &mut State, tx: Sender<Msg>) {
    if st.ups.applying {
        return;
    }
    st.ups.applying = true;
    std::thread::spawn(move || {
        let ok = exe().is_some_and(|e| std::process::Command::new(e).arg("apply-apps").stdin(std::process::Stdio::null()).status().is_ok_and(|s| s.success()));
        let _ = tx.send(Msg::UpsDone(ask(false), ok));
    });
}

/// карточка «готовы обновления» (своя, не карточка выпуска Neri)
pub const NOTE_ID: u32 = 9_400_002;

/// the card for an install that ended while the page was not open: what happened and what is left to do (the person restarts, Neri never does)
pub fn done_note(r: &Result<UpdState, String>, ok: bool) -> crate::dbus::Incoming {
    let (summary, body) = match r {
        _ if !ok => (crate::tf!("обновление не удалось", "the update did not finish", "a atualização não terminou"), crate::tf!("открой настройки → обновления: там сказано, что случилось", "open settings → updates: it says what happened", "abra configurações → atualizações: lá diz o que aconteceu")),
        Ok(s) if s.scheduled => (
            crate::tf!("обновления готовы", "updates are ready", "atualizações prontas"),
            crate::tf!("система обновится при следующем перезапуске", "the system updates at the next restart", "o sistema atualiza na próxima reinicialização"),
        ),
        Ok(_) => (crate::tf!("обновления установлены", "updates installed", "atualizações instaladas"), String::new()),
        Err(_) => (crate::tf!("обновление не удалось", "the update did not finish", "a atualização não terminou"), crate::tf!("открой настройки → обновления: там сказано, что случилось", "open settings → updates: it says what happened", "abra configurações → atualizações: lá diz o que aconteceu")),
    };
    crate::dbus::Incoming { entry: String::new(), open: String::new(), id: NOTE_ID + 1, app: "neri-update".into(), icon: String::new(), summary, body, actions: vec![("default".into(), crate::i18n::tr("подробнее").to_string())], urgency: 1, image: None, timeout: -1, progress: None }
}

/// когда была последняя карточка (секунды): не чаще раза в сутки, и это переживает перезапуск шелла
fn noted_path() -> std::path::PathBuf {
    neri_px::paths::state_dir().join("updates-noted")
}

/// стоит ли сказать карточкой: что-то новое (стало больше или есть защита) и сутки с прошлой карточки
pub(crate) fn worth_a_note(before: Option<&UpdState>, now: &UpdState, last_note: u64, t: u64) -> bool {
    let n = now.summary.total;
    if n == 0 || t.saturating_sub(last_note) < 24 * 3600 {
        return false;
    }
    let was = before.map(|b| b.summary.total).unwrap_or(0);
    n > was || now.summary.security > 0
}

impl App {
    pub fn on_ups(&mut self, r: Result<UpdState, String>) {
        let before = self.st.ups.state.clone();
        let u = &mut self.st.ups;
        u.checking = false;
        match r {
            Ok(s) => {
                let last: u64 = std::fs::read_to_string(noted_path()).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
                let t = neri_px::time::unix_now();
                // страница открыта — человек и так видит; иначе одна карточка в сутки
                let page_open = self.st.modal == Some(crate::app::Modal::Settings) && self.st.stab == "updates";
                if !page_open && worth_a_note(before.as_ref(), &s, last, t) {
                    crate::config::mkdirs(neri_px::paths::state_dir());
                    let _ = crate::config::write_state(&noted_path(), &t.to_string(), "the mark of the last update notice (it may be shown again)");
                    let body = if s.summary.security > 0 { crate::tf!("исправлений защиты: {}", "security fixes: {}", "correções de segurança: {}", s.summary.security) } else { String::new() };
                    let n = crate::dbus::Incoming { entry: String::new(), open: String::new(),
                        id: NOTE_ID,
                        app: "neri-update".into(),
                        icon: String::new(),
                        summary: crate::tf!("готово обновлений: {}", "{} updates are ready", "{} atualizações prontas", s.summary.total),
                        body,
                        actions: vec![("default".into(), crate::i18n::tr("подробнее").to_string())],
                        urgency: 1,
                        image: None,
                        timeout: -1,
                        progress: None,
                    };
                    self.st.ups.state = Some(s);
                    self.st.ups.err = None;
                    self.on_notif(n);
                    self.dirty(&SKind::Modal);
                    return;
                }
                u.state = Some(s);
                u.err = None;
            }
            Err(e) => u.err = Some(e),
        }
        self.dirty(&SKind::Modal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neri_updates::model::{summarize, Item};

    fn st(n: usize, security: bool) -> UpdState {
        let items: Vec<Item> = (0..n).map(|i| Item { group: Group::System, name: format!("p{i}"), version: "1".into(), kind: if security && i == 0 { Kind::Security } else { Kind::Normal }, from: String::new(), id: String::new() }).collect();
        UpdState { summary: summarize(&items), items, ..Default::default() }
    }

    #[test]
    fn up_to_date_is_only_said_after_a_good_recent_check() {
        let day = 24 * 3600;
        let now = 100 * day;
        // checking for the first time
        assert_eq!(head(true, false, 0, None, 0, now), Head::Checking);
        // a good, fresh check with nothing waiting
        assert_eq!(head(false, true, 0, None, now - 60, now), Head::UpToDate);
        // updates waiting beat everything: they were found by a check
        assert_eq!(head(false, true, 4, None, now - 60, now), Head::Ready(4));
        assert_eq!(head(false, true, 4, Some("offline".into()), now - 60, now), Head::Ready(4), "the last list is still true; the failure is on the line below");
        // the check failed and nothing is known to wait: never "up to date"
        assert_eq!(head(false, true, 0, Some("no network".into()), now - 60, now), Head::Failed("no network".into()));
        assert_eq!(head(false, false, 0, Some("PackageKit is busy".into()), 0, now), Head::Failed("PackageKit is busy".into()));
        // never checked (no state at all, or a state without a check time)
        assert_eq!(head(false, false, 0, None, 0, now), Head::NeverChecked);
        assert_eq!(head(false, true, 0, None, 0, now), Head::NeverChecked);
        // the last good check is older than a week
        assert_eq!(head(false, true, 0, None, now - 8 * day, now), Head::Stale(8 * day));
        assert_eq!(head(false, true, 0, None, now - 7 * day, now), Head::UpToDate, "exactly a week is still fresh");
        // a group is empty "as far as we know" only after a good, recent check
        assert!(fresh(true, &None, now - 60, now));
        assert!(!fresh(true, &Some("offline".into()), now - 60, now), "the check after it failed");
        assert!(!fresh(false, &None, 0, now), "no check yet");
        assert!(!fresh(true, &None, now - 8 * day, now), "older than a week");
        // checking again while a state exists keeps the known headline
        assert_eq!(head(true, true, 0, None, now - 60, now), Head::UpToDate);
    }

    /// UPD шаг 7: не чаще раза в сутки, только когда есть новое или защита
    #[test]
    fn one_note_a_day_and_only_for_something_new() {
        let day = 24 * 3600;
        assert!(worth_a_note(None, &st(3, false), 0, 2 * day), "first time something is waiting");
        assert!(!worth_a_note(None, &st(3, false), 2 * day - 60, 2 * day), "a note less than a day ago");
        assert!(!worth_a_note(Some(&st(3, false)), &st(3, false), 0, 2 * day), "the same list again: quiet");
        assert!(worth_a_note(Some(&st(3, false)), &st(3, true), 0, 2 * day), "a security fix is worth saying");
        assert!(!worth_a_note(None, &st(0, false), 0, 2 * day), "nothing waiting: quiet");
    }
}

const GROUPS: [(Group, &str, &str, &str); 4] = [(Group::Desktop, "Neri", "grid", "ups_open_desktop"), (Group::Apps, "программы", "tile", "ups_open_apps"), (Group::System, "система", "gear", "ups_open_system"), (Group::Firmware, "прошивки", "cpu", "ups_open_firmware")];

/// сколько в группе и коротко кто: «Firefox, Discord +3»; Neri — из своего обновителя (подписанные выпуски)
fn group_line(st: &State, g: Group) -> (usize, String) {
    if g == Group::Desktop {
        return match st.upd.info.as_ref().filter(|i| i.available && i.err.is_empty()) {
            Some(i) => (1, i.latest.clone()),
            None => (0, String::new()),
        };
    }
    let Some(s) = &st.ups.state else { return (0, String::new()) };
    match s.summary.names.iter().find(|n| n.0 == g) {
        Some((_, names, more)) => {
            let n = s.summary.by_group.iter().find(|b| b.0 == g).map(|b| b.1).unwrap_or(0);
            (n, if *more > 0 { format!("{} +{more}", names.join(", ")) } else { names.join(", ") })
        }
        None => (0, String::new()),
    }
}

/// сколько обновлений ждёт (все группы); бар ставит точку на шестерёнке (UPD шаг 7)
pub fn waiting(st: &State) -> usize {
    st.ups.state.as_ref().map(|s| s.summary.total).unwrap_or(0) + group_line(st, Group::Desktop).0
}

/// что стоит в заголовке страницы обновлений (K-10): «всё обновлено» — только после успешной недавней проверки
#[derive(Debug, PartialEq)]
pub enum Head {
    Checking,
    Ready(usize),
    /// проверка не вышла, и ничего не ждёт по прошлой: причина
    Failed(String),
    NeverChecked,
    /// последняя удачная проверка старше недели (секунд назад)
    Stale(u64),
    UpToDate,
}

/// неделя: старше — «всё обновлено» уже не утверждается
const STALE_S: u64 = 7 * 24 * 3600;

/// знаем ли мы по последней проверке, что в группе пусто: проверка была удачной (после неё нет ошибки) и не старше недели
pub fn fresh(has_state: bool, err: &Option<String>, checked: u64, now: u64) -> bool {
    has_state && err.is_none() && checked > 0 && now.saturating_sub(checked) <= STALE_S
}

/// заголовок по тому, что известно: идёт ли проверка, есть ли состояние, сколько ждёт, чем кончилась последняя проверка и когда была удачная.
/// Ждущие обновления по прошлой проверке остаются правдой («готово N»); «всё обновлено» без удачной свежей проверки — нет
pub fn head(checking: bool, has_state: bool, total: usize, err: Option<String>, checked: u64, now: u64) -> Head {
    if checking && !has_state {
        return Head::Checking;
    }
    if total > 0 {
        return Head::Ready(total);
    }
    if let Some(e) = err {
        return Head::Failed(e);
    }
    if !has_state || checked == 0 {
        return Head::NeverChecked;
    }
    let age = now.saturating_sub(checked);
    if age > STALE_S {
        return Head::Stale(age);
    }
    Head::UpToDate
}

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let u = &st.ups;
    let desk = group_line(st, Group::Desktop).0;
    let total = waiting(st);
    // ── вверху: медуза, одна фраза и что за ней стоит ─────────────────────
    let tx0 = b.x + 64;
    let err = u.err.clone().or_else(|| u.state.as_ref().and_then(|s| s.error.clone()));
    let (checked_at, now_s) = (u.state.as_ref().map_or(0, |s| s.checked), neri_px::time::unix_now());
    let known = fresh(u.state.is_some(), &err, checked_at, now_s);
    let h = head(u.checking, u.state.is_some(), total, err, checked_at, now_s);
    let (head, head_col) = match &h {
        Head::Checking => (crate::i18n::tr("проверяю…").to_string(), t.text_hi),
        Head::Ready(n) => (crate::tf!("готово обновлений: {}", "{} updates are ready", "{} atualizações prontas", n), t.text_hi),
        Head::Failed(_) => (crate::i18n::tr("не вышло проверить обновления").to_string(), t.warn),
        Head::NeverChecked => (crate::i18n::tr("обновления ещё не проверялись").to_string(), t.text_hi),
        Head::Stale(_) => (crate::i18n::tr("давно не проверялось").to_string(), t.warn),
        Head::UpToDate => (crate::i18n::tr("всё обновлено").to_string(), t.text_hi),
    };
    // the state as an icon in a box (the jellyfish is retired): a check, an arrow down, a clock, a warning
    let (icon, tint) = match &h {
        Head::UpToDate => ("check", t.ok),
        Head::Ready(_) => ("down", t.red),
        Head::Checking | Head::NeverChecked => ("clock", t.text_dim),
        Head::Failed(_) | Head::Stale(_) => ("close", t.warn),
    };
    let badge = R::new(b.x, b.y + 2, 48, 48);
    let flat = crate::setchrome::flat_page();
    if flat {
        // Orbit: a rounded tile tinted with the state's colour, the same anatomy as every tile of the shell
        ui.cv.rounded(badge, 14, tint.alpha(0.15));
        ui.cv.round_outline(badge, 14, tint.alpha(0.5));
    } else {
        ui.cv.pxbox(badge, &BoxStyle::new(t.surface, t.border));
    }
    ui.cv.icon_in(icon, badge, 4, tint);
    ui.cv.text_in(ui.f, font::px(24), R::new(tx0, b.y, b.w - 64, 30), &head, head_col);
    let mut parts: Vec<String> = vec![];
    if let Some(s) = &u.state {
        if s.summary.security > 0 {
            parts.push(crate::tf!("исправлений защиты: {}", "security fixes: {}", "correções de segurança: {}", s.summary.security));
        }
        if s.summary.restart {
            parts.push(crate::i18n::tr("нужен перезапуск").to_string());
        }
        if s.checked > 0 {
            parts.push(crate::tf!("проверено {}", "checked {}", "verificado {}", crate::updtab::ago(s.checked)));
        }
    }
    let (sub, sc) = match match &h { Head::Failed(e) => Some(e.clone()), _ => u.err.clone().or_else(|| u.state.as_ref().and_then(|s| s.error.clone())) } {
        Some(e) => (crate::tf!("не вышло проверить: {}", "check failed: {}", "falha na verificação: {}", e), t.warn),
        None => (parts.join("  ·  "), t.text_dim),
    };
    let sub = ui.f.elide(PX, &sub, b.w - 64);
    ui.cv.text_in(ui.f, PX, R::new(tx0, b.y + 32, b.w - 64, 20), &sub, sc);
    // ── главная кнопка и «проверить» ─────────────────────────────────────
    let by = b.y + 62;
    let has = |g: Group| u.state.as_ref().is_some_and(|s| s.summary.by_group.iter().any(|x| x.0 == g));
    // only a running install blocks the buttons; a check in the background (it can take a while) must not leave them dead
    let busy = u.applying || st.upd.busy.is_some();
    let bw = (b.w - 12) / 2;
    let (prepared, scheduled) = u.state.as_ref().map(|s| (s.prepared, s.scheduled)).unwrap_or((false, false));
    if scheduled {
        // всё готово: ставится при следующем перезапуске; перезапуск — только вторым щелчком, сам Neri не перезапускает
        ui.button(R::new(b.x, by, bw, 30), "перезапустить сейчас", "reboot", Tone::Primary, false, !busy, Act::SCycle("ups_reboot"));
        ui.button(R::new(b.x + bw + 12, by, bw, 30), "не ставить при перезапуске", "close", Tone::Plain, false, !busy, Act::SCycle("ups_unschedule"));
    } else if total > 0 || desk > 0 {
        // three plain choices (owner's request): the system (kernel and packages, installed at the restart you choose), the apps only, or everything
        let sys = has(Group::System) || has(Group::Firmware);
        let apps = has(Group::Apps);
        let w3 = (b.w - 24) / 3;
        ui.button(R::new(b.x, by, w3, 30), "система", "gear", if sys { Tone::Primary } else { Tone::Plain }, false, sys && !busy, Act::SCycle("ups_system"));
        ui.button(R::new(b.x + w3 + 12, by, w3, 30), "программы", "tile", Tone::Plain, false, apps && !busy, Act::SCycle("ups_apps"));
        ui.button(R::new(b.x + 2 * (w3 + 12), by, w3, 30), "всё", "down", if sys || apps || desk > 0 { Tone::Primary } else { Tone::Plain }, false, (sys || apps || desk > 0) && !busy, Act::SCycle("ups_all"));
    } else {
        ui.button(R::new(b.x, by, bw, 30), "проверить", "search", Tone::Primary, false, !busy, Act::SCycle("ups_check"));
    }
    // the installation's progress: a bar over the whole job and what it is doing
    let mut by = by;
    if let Some(pct) = bar_percent(&u.progress, u.applying) {
        by += 38;
        let bar = R::new(b.x, by, b.w, 14);
        if flat {
            ui.cv.gauge(bar, 40, (pct as f32 / 100.0).clamp(0.0, 1.0), t.red, t.surface.lerp(t.border, 0.3), 2);
        } else {
            ui.cv.pxbox(bar, &crate::gfx::BoxStyle::new(t.surface, t.border));
            let inner = bar.inset(2);
            ui.cv.fill(R::new(inner.x, inner.y, inner.w * pct as i32 / 100, inner.h), t.red);
        }
        let phase = u.progress.as_ref().map_or("", |p| p.1.as_str());
        let what = match phase {
            "apps" => crate::i18n::tr("обновляю приложения"),
            "system" => crate::i18n::tr("скачиваю обновления системы"),
            _ => crate::i18n::tr("начинаю"),
        };
        ui.text_in(PX, R::new(b.x, by + 18, b.w - 60, 20), what, t.text_dim);
        ui.text_right(PX, R::new(b.x, by + 18, b.w, 20), &format!("{pct}%"), t.text_dim);
        by += 8;
    }
    let mut y = by + 44;
    let snap_line = u.state.as_ref().and_then(|s| s.snapshot).map(|n| crate::tf!("снимок системы №{} сделан перед обновлением (файлы возвращаются из него)", "system snapshot {} taken before the update (files can be brought back from it)", "snapshot {} do sistema feito antes da atualização (os arquivos podem ser recuperados dele)", n));
    let note = if scheduled {
        Some("обновления системы поставятся при следующем перезапуске: окна закроются только тогда, и только по твоей команде")
    } else if prepared && (has(Group::System) || has(Group::Firmware)) {
        Some("скачано и проверено; ставится при перезапуске, который выберешь ты — ничего не меняется под открытыми окнами")
    } else {
        None
    };
    if let Some(n) = note {
        y += ui.wrap(PX, R::new(b.x, y - 6, b.w, 36), n, t.text_dim, 2) + 4;
    }
    if let (true, Some(l)) = (scheduled, &snap_line) {
        ui.cv.text_in(ui.f, PX, R::new(b.x, y - 4, b.w, 18), l, t.ok);
        y += 20;
    }
    // «обновляю…» — только когда ниже нет хода установки самой Neri (он говорит то же подробнее)
    if u.applying || (st.upd.busy.is_some() && u.advanced) {
        ui.cv.text_in(ui.f, PX, R::new(b.x, y - 8, b.w, 18), crate::i18n::tr("обновляю…"), t.red);
        y += 14;
    }
    // ── группы ───────────────────────────────────────────────────────────
    // Orbit: the groups sit in one glass card with a caption, like the sections of every other page
    if flat {
        y = crate::setchrome::section(ui, b.x, y - 6, b.w, "ожидает обновления") - 6;
    }
    for (g, name, icon, act) in GROUPS {
        let (n, line) = group_line(st, g);
        let r = R::new(b.x, y, b.w, 30);
        let open = u.open == Some(g) && n > 0;
        let hov = ui.hover(r);
        if hov || open {
            if flat {
                ui.cv.rounded(r, 8, t.surface_hi.alpha(0.6));
            } else {
                ui.cv.fill(r, t.surface_hi.alpha(0.5));
            }
        }
        ui.cv.icon(icon, r.x + 6, r.y + 8, 2, if n > 0 { t.red } else { t.text_faint });
        ui.text_in(PX, R::new(r.x + 30, r.y, 120, r.h), name, if n > 0 { t.text } else { t.text_dim });
        // «свежее» — только когда есть удачная свежая проверка; иначе это неизвестно (K-10)
        let what = if n == 0 { crate::i18n::tr(if known { "свежее" } else { "неизвестно" }).to_string() } else { line };
        let what = ui.f.elide(PX, &what, r.w - 210);
        ui.cv.text_in(ui.f, PX, R::new(r.x + 160, r.y, r.w - 210, r.h), &what, if n > 0 { t.text_dim } else { t.text_faint });
        if n > 0 {
            let c = n.to_string();
            let cw = ui.f.width(PX, &c) + 14;
            let chip = R::new(r.right() - cw - 6, r.y + 6, cw, 18);
            if flat {
                ui.cv.rounded(chip, 9, t.red.alpha(0.25));
            } else {
                ui.cv.fill(chip, t.red.alpha(0.25));
            }
            ui.cv.text_center(ui.f, PX, R::new(r.right() - cw - 6, r.y + 6, cw, 18), &c, t.text);
            ui.note(neri_px::a11y::Role::Button, name, &what, r, false, open, true, 0.0);
            ui.zone(r, Act::SCycle(act), Cur::Pointer);
        }
        y += 32;
        if open {
            y = list(ui, st, g, R::new(b.x + 30, y, b.w - 30, (b.bottom() - 70 - y).clamp(40, 200)));
        }
    }
    // ── Neri сама: ход установки, итог и отказ подписи видны здесь, а не только под «дополнительно» ──
    if !u.advanced {
        let nu = &st.upd;
        let sig_bad = nu.info.as_ref().filter(|i| i.available && i.err.is_empty() && nu.busy.is_none() && nu.done.is_none()).filter(|i| !i.sig_ok(&st.set.update_verify));
        if let Some(p) = &nu.busy {
            let (step, name) = crate::upinstall::step_of(p);
            let line = crate::tf!("Neri: ставлю — {}", "Neri: installing — {}", "Neri: instalando — {}", name);
            let line = ui.f.elide(PX, &line, b.w);
            ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 18), &line, t.red);
            let v = match step {
                Some((k, n)) => (k.saturating_sub(1) as f32 + 0.5) / n as f32,
                None => 0.04,
            };
            ui.cv.gauge(R::new(b.x, y + 22, b.w, 8), 40, v.clamp(0.0, 1.0), t.red, t.surface.lerp(t.border, 0.3), 2);
            y += 38;
            if !nu.log.is_empty() {
                crate::updtab::console(ui, R::new(b.x, y, b.w, 120), &nu.log, true);
                y += 128;
            }
        } else if let Some((ok, txt)) = &nu.done {
            let line = ui.f.elide(PX, &format!("Neri: {txt}"), b.w);
            ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 18), &line, if *ok { t.ok } else { t.warn });
            y += 24;
        } else if let Some(i) = sig_bad {
            // «обновить сейчас» молча пропускала Neri при плохой подписи: теперь это сказано, и есть кнопка «всё равно»
            let line = crate::tf!("Neri {}: подпись не проходит ({}) — не ставлю", "Neri {}: the signature does not pass ({}) — not installing", "Neri {}: a assinatura não confere ({}) — não instalo", i.latest, crate::update::sig_text(&i.sig));
            let line = ui.f.elide(PX, &line, b.w);
            ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 18), &line, t.warn);
            let label = if nu.confirm_force { "точно? ещё раз" } else { "ставить всё равно" };
            ui.button(R::new(b.x, y + 24, 200, 26), label, "down", if nu.confirm_force { Tone::Primary } else { Tone::Plain }, false, true, Act::SCycle("update_force"));
            y += 60;
        }
    }
    // ── как прошло последнее обновление при перезапуске (UPD шаг 5) ──
    if let Some((ok, n, err)) = u.state.as_ref().and_then(|s| s.last.clone()) {
        let line = if ok {
            crate::tf!("последнее обновление при перезапуске прошло: пакетов {}", "the last restart-time update worked: {} packages", "a última atualização ao reiniciar funcionou: {} pacotes", n)
        } else {
            crate::tf!("последнее обновление при перезапуске не прошло: {}", "the last restart-time update failed: {}", "a última atualização ao reiniciar falhou: {}", err)
        };
        let line = ui.f.elide(PX, &line, b.w);
        ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 18), &line, if ok { t.ok } else { t.warn });
        y += 24;
    }
    // ── дополнительно: канал, подписи, сама ли проверяет, откат ───────────
    y += 6;
    let ar = R::new(b.x, y, b.w, 26);
    ui.cv.icon(if u.advanced { "down" } else { "right" }, ar.x + 6, ar.y + 6, 1, t.text_faint);
    ui.text_in(PX, R::new(ar.x + 22, ar.y, ar.w - 22, ar.h), "дополнительно: канал, подписи, откат", t.text_faint);
    ui.note(neri_px::a11y::Role::Button, "дополнительно: канал, подписи, откат", "", ar, false, u.advanced, true, 0.0);
    ui.zone(ar, Act::SCycle("ups_advanced"), Cur::Pointer);
    if u.advanced {
        // «что-то сломалось?»: что делать и чем это не является (откат всей системы одной кнопкой не обещается)
        let snap = u.state.as_ref().and_then(|s| s.snapshot);
        let how = match snap {
            Some(n) => crate::tf!("что-то сломалось? «откатить» ниже возвращает прежнюю версию Neri (не раньше Neri 3.4). Файлы системы — из снимка №{n}: sudo snapper -c root undochange {n}..0 /путь. Загрузить систему из снимка целиком кнопкой нельзя", "something broke? «roll back» below brings back the previous Neri (not earlier than Neri 3.4). System files come back from snapshot {n}: sudo snapper -c root undochange {n}..0 /path. Booting a whole snapshot is not a button", "algo quebrou? «reverter» abaixo traz de volta o Neri anterior (não antes do Neri 3.4). Os arquivos do sistema voltam do snapshot {n}: sudo snapper -c root undochange {n}..0 /caminho. Iniciar um snapshot inteiro não é um botão").replace("{n}", &n.to_string()),
            None => crate::tf!("что-то сломалось? «откатить» ниже возвращает прежнюю версию Neri (не раньше Neri 3.4). Для системы снимков нет: с snapper (btrfs) перед обновлением делается снимок", "something broke? «roll back» below brings back the previous Neri (not earlier than Neri 3.4). The system has no snapshot here: with snapper (btrfs) one is taken before an update", "algo quebrou? «reverter» abaixo traz de volta o Neri anterior (não antes do Neri 3.4). O sistema não tem snapshot aqui: com o snapper (btrfs) um é feito antes de atualizar"),
        };
        let hh = ui.wrap(PX, R::new(b.x + 22, y + 30, b.w - 22, 80), &how, t.text_dim, 4);
        // то, что было страницей «рабочий стол»: версия, канал, подписи, сама ли проверяет, откат (листается вместе со страницей)
        crate::updtab::advanced(ui, st, R::new(b.x, y + 38 + hh, b.w, 440));
    }
}

/// список одной группы: имя, версия, отметка «защита»
fn list(ui: &mut Ui, st: &State, g: Group, r: R) -> i32 {
    let t = ui.t;
    let mut y = r.y;
    if g == Group::Desktop {
        if let Some(i) = st.upd.info.as_ref() {
            for n in i.notes().iter().take(((r.h) / 18) as usize) {
                let line = ui.f.elide(PX, n, r.w - 10);
                ui.cv.text_in(ui.f, PX, R::new(r.x, y, r.w, 18), &line, t.text_dim);
                y += 18;
            }
        }
        return y + 6;
    }
    let Some(s) = &st.ups.state else { return y };
    let items: Vec<_> = s.items.iter().filter(|i| i.group == g).collect();
    let rows = (r.h / 18).max(1) as usize;
    for i in items.iter().take(rows) {
        let mark = if i.kind == Kind::Security { format!("  ·  {}", crate::i18n::tr("защита")) } else { String::new() };
        let line = format!("{}  {}{mark}", i.name, i.version);
        let line = ui.f.elide(PX, &line, r.w - 10);
        ui.cv.text_in(ui.f, PX, R::new(r.x, y, r.w, 18), &line, if i.kind == Kind::Security { t.warn } else { t.text_dim });
        y += 18;
    }
    if items.len() > rows {
        ui.cv.text_in(ui.f, PX, R::new(r.x, y, r.w, 18), &crate::tf!("и ещё {}", "and {} more", "e mais {}", items.len() - rows), t.text_faint);
        y += 18;
    }
    y + 6
}
