// Центр уведомлений: то, что не про рисование одной карточки (это notif.rs).
//   * look — свои скругление, непрозрачность, рамка, тень и размытие карточек и центра; «кто главнее» выбирает человек
//     (`notifOverride`): "surface" — своё значение главнее, "global" — общее навязано; не задано = как общее
//   * persistence — история переживает перезапуск: файл 600 в каталоге состояния, предел по числу и по байтам,
//     тексты никуда не пишутся, кроме этого файла (ни в журнал, ни в stderr)
//   * nav — выбор карточки клавишами в открытом центре
// Формы и цвета — из темы (widgetpanel), здесь только какие значения брать.
// i18n: none

use crate::config::Settings;
use crate::notif::Note;
use crate::widgetpanel::Opts;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

// ── кто главнее ────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// своё значение главнее общего
    Surface,
    /// общее навязано: своё хранится, но не действует
    Global,
}

pub fn mode(s: &Settings) -> Mode {
    if s.notif_override == "global" { Mode::Global } else { Mode::Surface }
}

/// число, где «не задано» — отрицательное (то же, что `overrides::effective` в ветке search-v2: сигнатура одна, потом заменится на неё)
pub fn effective(surface: i32, global: i32, mode: Mode) -> i32 {
    match mode {
        Mode::Global => global,
        Mode::Surface if surface < 0 => global,
        Mode::Surface => surface,
    }
}

/// число, где «не задано» — 0 (непрозрачность)
pub fn effective_alpha(surface: f32, global: f32, mode: Mode) -> f32 {
    match mode {
        Mode::Global => global,
        Mode::Surface if surface <= 0.0 => global,
        Mode::Surface => surface,
    }
}

/// форма подложки карточек: радиус, рамка, тень (-1 — как задумано стилем) и непрозрачность (0 — как задумано)
pub fn plate(s: &Settings) -> (f32, Opts) {
    let m = mode(s);
    let alpha = effective_alpha(s.notif_alpha, s.popup_alpha, m);
    let o = Opts { radius: effective(s.notif_radius, s.radius, m), border: effective(s.notif_border, -1, m), shadow: effective(s.notif_shadow, -1, m), spread_cap: 0, dy: -1, highlight: true, blur: true };
    (alpha, o)
}

/// что-то отличается от прежнего вида: тогда карточка рисуется общей подложкой с этими значениями, иначе — как раньше
pub fn customised(s: &Settings) -> bool {
    let (a, o) = plate(s);
    a > 0.0 || o.radius >= 0 || o.border >= 0 || o.shadow >= 0
}

/// размытие фона: своё, если задано, иначе общее (`blurShell`); в облегчённом режиме — никогда
pub fn blur_on(s: &Settings) -> bool {
    !s.lite && effective(s.notif_blur, s.blur_shell as i32, mode(s)) == 1
}

/// подложка карточки по своим значениям; false — своих нет, рисуй как раньше
pub fn paint(ui: &mut crate::ui::Ui, st: &crate::app::State, r: crate::gfx::R) -> bool {
    if !customised(&st.set) {
        return false;
    }
    let (alpha, o) = plate(&st.set);
    crate::widgetpanel::paint_opts(ui, st, "glass", alpha, o, r);
    true
}

// ── клавиши в центре ───────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Up,
    Down,
    First,
    Last,
}

/// куда перейти выбору: `cur` — позиция в списке из `len` строк (None — ничего не выбрано); пустой список — None
pub fn step(len: usize, cur: Option<usize>, mv: Move) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match (mv, cur) {
        (Move::First, _) | (Move::Down, None) => 0,
        (Move::Last, _) | (Move::Up, None) => len - 1,
        (Move::Down, Some(i)) => (i + 1).min(len - 1),
        (Move::Up, Some(i)) => i.saturating_sub(1).min(len - 1),
    })
}

/// записи центра в порядке на экране: одиночная — сама; группа — её свежая, а раскрытая — все; поиск оставляет подходящие
pub fn visible_ids(history: &[Note], q: &str, open: Option<&str>) -> Vec<u32> {
    let q = q.trim();
    let mut out = vec![];
    for (key, idx) in crate::notif::groups(history) {
        let idx: Vec<usize> = idx.into_iter().filter(|i| q.is_empty() || crate::notif::matches_query(&history[*i], q)).collect();
        match idx.as_slice() {
            [] => {}
            [one] => out.push(history[*one].id),
            many if open == Some(key.as_str()) => out.extend(many.iter().map(|i| history[*i].id)),
            many => out.push(history[many[0]].id),
        }
    }
    out
}

/// непрочитанных: записей, пришедших после того, как центр закрылся в последний раз
pub fn unread_label(n: u32) -> String {
    if n > 99 { "99+".to_string() } else { n.to_string() }
}

// ── история на диске ───────────────────────────────────────────────────────

/// сколько байт самое большее лежит на диске; лишнее старое отбрасывается
pub const MAX_BYTES: usize = 256 * 1024;
const MAX_FIELD: usize = 1000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Saved {
    pub app: String,
    pub icon: String,
    pub summary: String,
    pub body: String,
    pub critical: bool,
    pub time: String,
    pub count: u32,
    /// когда пришло, секунды Unix
    pub at: u64,
}

impl Default for Saved {
    fn default() -> Self {
        Saved { app: String::new(), icon: String::new(), summary: String::new(), body: String::new(), critical: false, time: String::new(), count: 1, at: 0 }
    }
}

fn cap(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn path() -> std::path::PathBuf {
    crate::config::state_dir().join("notifications.json")
}

pub fn pack(history: &[Note], limit: usize, now: u64) -> Vec<Saved> {
    history
        .iter()
        .take(limit)
        .map(|n| Saved {
            app: cap(&n.app, 128),
            icon: cap(&n.icon, 256),
            summary: cap(&n.summary, MAX_FIELD),
            body: cap(&n.body, MAX_FIELD),
            critical: n.critical,
            time: cap(&n.time, 8),
            count: n.count,
            at: now.saturating_sub(n.born.elapsed().as_secs()),
        })
        .collect()
}

/// текст файла: новые первыми, пока влезает в `max` байт
pub fn encode(list: &[Saved], max: usize) -> String {
    let mut keep = list.len();
    loop {
        let text = serde_json::to_string(&list[..keep]).unwrap_or_else(|_| "[]".into());
        if text.len() <= max || keep == 0 {
            return text;
        }
        keep = keep * 3 / 4;
    }
}

/// разбор файла: испорченное — пусто (и это не молча: решает вызывающий), лишнее обрезается
pub fn decode(text: &str, limit: usize) -> Result<Vec<Saved>, String> {
    let mut v: Vec<Saved> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    v.truncate(limit);
    for s in &mut v {
        s.app = cap(&s.app, 128);
        s.icon = cap(&s.icon, 256);
        s.summary = cap(&s.summary, MAX_FIELD);
        s.body = cap(&s.body, MAX_FIELD);
        s.time = cap(&s.time, 8);
        s.count = s.count.clamp(1, 9999);
    }
    Ok(v)
}

/// записи → карточки истории; id из старшей части (D-Bus считает с единицы), возраст — по часам Unix
pub fn revive(list: Vec<Saved>, now: u64) -> Vec<Note> {
    let t0 = Instant::now();
    list.into_iter()
        .enumerate()
        .map(|(i, s)| Note {
            id: u32::MAX - 1 - i as u32,
            app: s.app,
            icon: s.icon,
            summary: s.summary,
            body: s.body,
            actions: vec![],
            critical: s.critical,
            image: None,
            born: t0.checked_sub(Duration::from_secs(now.saturating_sub(s.at))).unwrap_or(t0),
            time: s.time,
            life: 0.0,
            left: 0.0,
            count: s.count,
            progress: None,
            entry: String::new(), open: String::new(),
        })
        .collect()
}

/// a snoozed card on disk: the note and the Unix second it comes back at (a restart or a crash must not lose it)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SavedSnooze {
    pub note: Saved,
    pub due: u64,
}

pub fn snooze_path() -> std::path::PathBuf {
    crate::config::state_dir().join("snoozed.json")
}

pub fn pack_snoozed(list: &[crate::notif::Snoozed], now: u64) -> Vec<SavedSnooze> {
    list.iter()
        .take(100)
        .map(|(at, n)| SavedSnooze {
            note: pack(std::slice::from_ref(n), 1, now).into_iter().next().unwrap_or_default(),
            due: now + at.saturating_duration_since(Instant::now()).as_secs(),
        })
        .collect()
}

/// back into the snoozed list: a card whose time has passed while the shell was away is due at once
pub fn revive_snoozed(list: Vec<SavedSnooze>, now: u64) -> Vec<crate::notif::Snoozed> {
    let t0 = Instant::now();
    list.into_iter()
        .take(100)
        .enumerate()
        .map(|(i, s)| {
            let mut n = revive(vec![Saved { summary: cap(&s.note.summary, MAX_FIELD), body: cap(&s.note.body, MAX_FIELD), app: cap(&s.note.app, 128), icon: cap(&s.note.icon, 256), time: cap(&s.note.time, 8), count: s.note.count.clamp(1, 9999), ..s.note }], now).remove(0);
            n.id = u32::MAX - 5000 - i as u32;
            n.life = 6.0;
            n.left = 6.0;
            (t0 + Duration::from_secs(s.due.saturating_sub(now)), n)
        })
        .collect()
}

/// признак «изменилось ли»: число, идентификаторы и счётчики; тексты не хешируются и нигде не лежат
pub fn signature(history: &[Note]) -> u64 {
    history.iter().fold(history.len() as u64, |a, n| a.wrapping_mul(31).wrapping_add(n.id as u64 * 7 + n.count as u64))
}

impl crate::app::App {
    /// при запуске: вернуть историю с диска (если включено); битый файл — в stderr без содержимого и пустая история
    pub fn notif_load(&mut self) {
        if !self.st.set.notif_persist {
            return;
        }
        if let Ok(text) = std::fs::read_to_string(snooze_path()) {
            match serde_json::from_str::<Vec<SavedSnooze>>(&text) {
                Ok(list) => {
                    self.st.notifs.snoozed = revive_snoozed(list, now_unix());
                    self.st.snooze_sig = self.st.notifs.snoozed.iter().fold(self.st.notifs.snoozed.len() as u64, |a, (_, n)| a.wrapping_mul(31).wrapping_add(n.id as u64));
                }
                Err(e) => eprintln!("neri: the saved snoozed notifications are unreadable and were skipped: {e}"),
            }
        }
        let p = path();
        let Ok(text) = std::fs::read_to_string(&p) else { return };
        let limit = self.st.set.notif_history.clamp(10, 500) as usize;
        match decode(&text, limit) {
            Ok(list) => {
                let mut notes = revive(list, now_unix());
                notes.sort_by_key(|n| std::cmp::Reverse(n.born));
                self.st.notifs.history = notes;
                self.st.notif_sig = signature(&self.st.notifs.history);
            }
            Err(e) => eprintln!("neri: the saved notifications at {} are unreadable and were skipped: {e}", p.display()),
        }
    }

    /// раз в тик: если история изменилась (не чаще раза в 5 с), записать; выключили сохранение — файл удаляется
    pub fn notif_save_tick(&mut self) {
        if !self.st.set.notif_persist {
            if self.st.notif_sig != 0 {
                self.st.notif_sig = 0;
                if let Err(e) = std::fs::remove_file(path()) {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        eprintln!("neri: could not remove the saved notifications: {e}");
                    }
                }
            }
            return;
        }
        // the snoozed list is saved when it changes (a snooze, a wake-up), with the same pace and the same private-file write
        let ssig = self.st.notifs.snoozed.iter().fold(self.st.notifs.snoozed.len() as u64, |a, (_, n)| a.wrapping_mul(31).wrapping_add(n.id as u64));
        if ssig != self.st.snooze_sig && self.st.notif_saved.elapsed() >= Duration::from_secs(5) {
            let text = serde_json::to_string(&pack_snoozed(&self.st.notifs.snoozed, now_unix())).unwrap_or_else(|_| "[]".into());
            if crate::config::write_state(&snooze_path(), &text, "saving the snoozed notifications").is_ok() {
                self.st.snooze_sig = ssig;
            }
        }
        let sig = signature(&self.st.notifs.history);
        if sig == self.st.notif_sig || self.st.notif_saved.elapsed() < Duration::from_secs(5) {
            return;
        }
        let limit = self.st.set.notif_history.clamp(10, 500) as usize;
        let text = encode(&pack(&self.st.notifs.history, limit, now_unix()), MAX_BYTES);
        self.st.notif_saved = Instant::now();
        // write_state: частный файл, замена целиком, ошибка названа и не молчит
        if crate::config::write_state(&path(), &text, "saving the notification history").is_ok() {
            self.st.notif_sig = sig;
        }
    }

    /// заглушить программу записи: дальше её карточки не всплывают, а идут в историю
    pub fn notif_mute_app(&mut self, id: u32) {
        let Some(app) = self.st.notifs.get(id).map(|n| n.app.clone()).filter(|a| !a.is_empty()) else { return };
        if !crate::notif::is_muted(&self.st.set.notif_muted, &app) {
            let list = &mut self.st.set.notif_muted;
            if !list.trim().is_empty() {
                list.push_str(", ");
            }
            list.push_str(&app);
            self.settings_changed();
        }
        self.st.notifs.remove(id, false);
        crate::dbus::notif_closed(id, 2);
        self.sync_notifs();
        self.dirty(&crate::app::SKind::Popup);
        self.toast_note("уведомления", &crate::tf!("{}: заглушено, её уведомления идут в историю (настройки → уведомления)", "{}: muted, its notifications go to history (settings → notifications)", "{}: silenciado, as notificações vão para o histórico (configurações → notificações)", app));
    }

    /// клавиши открытого центра (поле поиска не в фокусе): ↑↓ Home End — выбор, Enter — открыть, Del — убрать, S — отложить на 10 минут,
    /// M — заглушить программу, R — ответить, / — поиск, Shift+Del — очистить всё; true — клавиша съедена
    pub fn notif_centre_key(&mut self, e: &smithay_client_toolkit::seat::keyboard::KeyEvent) -> bool {
        use smithay_client_toolkit::seat::keyboard::Keysym;
        let ids = visible_ids(&self.st.notifs.history, &self.st.notif_q.text, self.st.notif_open.as_deref());
        let cur = self.st.notif_sel.and_then(|id| ids.iter().position(|x| *x == id));
        let mv = match e.keysym {
            Keysym::Down | Keysym::j => Some(Move::Down),
            Keysym::Up | Keysym::k => Some(Move::Up),
            Keysym::Home => Some(Move::First),
            Keysym::End => Some(Move::Last),
            _ => None,
        };
        if let Some(mv) = mv {
            self.st.notif_sel = step(ids.len(), cur, mv).map(|i| ids[i]);
            self.dirty(&crate::app::SKind::Popup);
            return true;
        }
        let shift = self.mods.shift;
        match (e.keysym, self.st.notif_sel) {
            (Keysym::slash, _) => {
                self.st.field_focus = Some("notifq");
                self.resize_popup();
            }
            (Keysym::Delete | Keysym::BackSpace, _) if shift => self.notif_clear_all(),
            (Keysym::Delete | Keysym::BackSpace, Some(id)) => {
                // следующая запись принимает выбор
                let next = cur.and_then(|i| ids.get(i + 1).or_else(|| i.checked_sub(1).and_then(|j| ids.get(j)))).copied();
                self.click_act(crate::ui::Act::NotifDel(id));
                self.st.notif_sel = next.filter(|n| *n != id);
            }
            (Keysym::s, Some(id)) => self.click_act(crate::ui::Act::NotifSnooze(id)),
            (Keysym::m, Some(id)) => self.notif_mute_app(id),
            (Keysym::r, Some(id)) if self.st.notifs.get(id).is_some_and(|n| n.actions.iter().any(|a| a.0 == "inline-reply")) => self.reply_open(id),
            (Keysym::Return | Keysym::KP_Enter, Some(id)) => {
                // свёрнутая группа раскрывается, одиночная запись — как щелчок
                let key = self.st.notifs.get(id).map(|n| crate::notif::group_key(&n.app));
                let many = key.as_deref().is_some_and(|k| self.st.notifs.history.iter().filter(|n| crate::notif::group_key(&n.app) == k).count() > 1);
                if many && self.st.notif_open != key {
                    self.st.notif_open = key;
                    self.dirty(&crate::app::SKind::Popup);
                    self.resize_popup();
                } else {
                    self.notif_click(id, true);
                    self.dirty(&crate::app::SKind::Popup);
                }
            }
            (Keysym::Escape, Some(_)) => {
                self.st.notif_sel = None;
                self.dirty(&crate::app::SKind::Popup);
            }
            _ => return false,
        }
        true
    }

    /// действие центра с клавиатуры — тот же путь, что у щелчка по кнопке на карточке
    fn click_act(&mut self, a: crate::ui::Act) {
        let sid = self.find(&crate::app::SKind::Popup).first().copied().unwrap_or(0);
        self.on_click(a, 0x110, sid, crate::gfx::R::new(0, 0, 0, 0), false);
    }

    /// центр открыт — всё прочитано
    pub fn notif_mark_read(&mut self) {
        if self.st.notifs.unread != 0 {
            self.st.notifs.unread = 0;
            self.dirty(&crate::app::SKind::Bar);
            self.dirty(&crate::app::SKind::Taskbar);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(i: u32, summary: &str) -> Note {
        let mut n = revive(vec![Saved { summary: summary.into(), at: now_unix(), ..Saved::default() }], now_unix()).remove(0);
        n.id = i;
        n
    }

    #[test]
    fn a_snoozed_card_survives_a_restart_and_a_late_one_is_due_at_once() {
        let now = now_unix();
        let list = vec![(Instant::now() + Duration::from_secs(600), note(5, "later")), (Instant::now(), note(6, "now"))];
        let saved = pack_snoozed(&list, now);
        assert!(saved[0].due >= now + 598 && saved[0].due <= now + 600, "ten minutes from now: {}", saved[0].due - now);
        let text = serde_json::to_string(&saved).unwrap();
        let back = revive_snoozed(serde_json::from_str(&text).unwrap(), now);
        assert_eq!(back[0].1.summary, "later");
        assert!(back[0].0 > Instant::now() + Duration::from_secs(590));
        // the shell was away for an hour: the saved time has passed, the card comes back at once
        let late = revive_snoozed(serde_json::from_str(&text).unwrap(), now + 3600);
        assert!(late[0].0 <= Instant::now(), "a card whose time passed is due");
        assert!(back[0].1.life > 0.0, "and it stays up for a while when it returns");
    }

    #[test]
    fn the_effective_value_follows_the_mode() {
        assert_eq!(effective(-1, 8, Mode::Surface), 8, "unset follows the global");
        assert_eq!(effective(3, 8, Mode::Surface), 3, "own wins");
        assert_eq!(effective(3, 8, Mode::Global), 8, "global is forced");
        assert_eq!(effective_alpha(0.0, 0.9, Mode::Surface), 0.9);
        assert_eq!(effective_alpha(0.5, 0.9, Mode::Surface), 0.5);
        assert_eq!(effective_alpha(0.5, 0.9, Mode::Global), 0.9);
    }

    #[test]
    fn the_default_look_is_not_customised_and_a_forced_global_hides_own_values() {
        let mut s = Settings::default();
        assert!(!customised(&s));
        s.notif_radius = 12;
        assert!(customised(&s));
        assert_eq!(plate(&s).1.radius, 12);
        s.notif_override = "global".into();
        assert!(!customised(&s), "forced global: the own radius does nothing");
        s.notif_override = "surface".into();
        s.notif_blur = 0;
        assert!(!blur_on(&s), "own blur off beats the global on");
        s.notif_override = "global".into();
        assert!(blur_on(&s));
        s.lite = true;
        assert!(!blur_on(&s), "lite never blurs");
    }

    #[test]
    fn the_selection_moves_and_stops_at_the_ends() {
        assert_eq!(step(0, None, Move::Down), None);
        assert_eq!(step(3, None, Move::Down), Some(0));
        assert_eq!(step(3, None, Move::Up), Some(2));
        assert_eq!(step(3, Some(2), Move::Down), Some(2));
        assert_eq!(step(3, Some(0), Move::Up), Some(0));
        assert_eq!(step(3, Some(1), Move::Last), Some(2));
        assert_eq!(step(3, Some(1), Move::First), Some(0));
        assert_eq!(step(2, Some(9), Move::Up), Some(1), "a stale position is pulled back inside");
    }

    #[test]
    fn the_screen_order_collapses_groups_and_follows_the_search() {
        let mk = |id: u32, app: &str, s: &str| {
            let mut n = note(id, s);
            n.app = app.into();
            n
        };
        let h = vec![mk(1, "mail", "hello"), mk(2, "chat", "yo"), mk(3, "mail", "invoice")];
        assert_eq!(visible_ids(&h, "", None), vec![1, 2], "a group shows its newest");
        assert_eq!(visible_ids(&h, "", Some("mail")), vec![1, 3, 2], "an open group shows all");
        assert_eq!(visible_ids(&h, "invoice", None), vec![3], "the search keeps the matches");
        assert!(visible_ids(&h, "zzz", None).is_empty());
    }

    #[test]
    fn the_history_survives_a_round_trip_and_the_size_is_capped() {
        let h = vec![note(1, "one"), note(2, "two")];
        let packed = pack(&h, 50, now_unix());
        let back = decode(&encode(&packed, MAX_BYTES), 50).unwrap();
        assert_eq!(back, packed);
        let revived = revive(back, now_unix());
        assert_eq!(revived.len(), 2);
        assert_eq!(revived[0].summary, "one");
        assert!(revived.iter().all(|n| n.id > 1_000_000), "ids stay clear of the ones D-Bus hands out");
        let big: Vec<Saved> = (0..500).map(|i| Saved { summary: format!("{i}{}", "x".repeat(900)), ..Saved::default() }).collect();
        let text = encode(&big, MAX_BYTES);
        assert!(text.len() <= MAX_BYTES);
        let kept = decode(&text, 500).unwrap();
        assert!(!kept.is_empty() && kept[0].summary.starts_with('0'), "the newest stay");
        assert_eq!(decode("{not json", 10).is_err(), true, "a broken file is reported, not guessed");
        assert_eq!(decode(&encode(&big, MAX_BYTES), 3).unwrap().len(), 3, "the limit cuts the list");
    }

    #[test]
    fn the_signature_changes_with_the_history_and_not_with_the_text() {
        let a = vec![note(1, "a")];
        let b = vec![note(1, "completely different text")];
        assert_eq!(signature(&a), signature(&b), "texts are not part of it");
        assert_ne!(signature(&a), signature(&[note(1, "a"), note(2, "b")]));
        assert_eq!(unread_label(120), "99+");
    }
}
