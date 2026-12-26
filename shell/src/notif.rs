// Уведомления: карточки справа под баром, лентой. ЛКМ — действие по
// умолчанию, × — убрать, наведение — не гаснет, срочные висят. Все — в истории (календарь).
// Тут же всплывашка громкости и раскладки (OSD).

use crate::app::{App, SKind, State};
use crate::clock::local_now;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, Img, R};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shell::WaylandSurface;
use std::rc::Rc;
use std::time::Instant;

pub use crate::dbus::Incoming;

pub const W: i32 = 370;
/// самая большая картинка в карточке (превью скриншота); больше — уменьшается при отрисовке
pub const IMG_W: i32 = 112;
pub const IMG_H: i32 = 72;

/// место под картинку уведомления: её размер, вписанный в IMG_W×IMG_H
fn img_size(img: &Img) -> (i32, i32) {
    let (w, h) = (img.w.max(1), img.h.max(1));
    if w <= IMG_W && h <= IMG_H {
        return (w, h);
    }
    let k = (IMG_W as f32 / w as f32).min(IMG_H as f32 / h as f32);
    (((w as f32 * k).round() as i32).max(1), ((h as f32 * k).round() as i32).max(1))
}

pub struct Note {
    pub id: u32,
    pub app: String,
    pub icon: String,
    pub summary: String,
    pub body: String,
    pub actions: Vec<(String, String)>,
    pub critical: bool,
    pub image: Option<Rc<Img>>,
    pub born: Instant,
    pub time: String,
    pub life: f32,
    pub left: f32,
    /// сколько раз пришло одно и то же (×N): повтор не плодит карточки
    pub count: u32,
    /// ход дела, % (подсказка «value»): полоса на карточке
    pub progress: Option<u8>,
    /// desktop entry of the sender (the `desktop-entry` hint), empty when it gave none
    pub entry: String,
    /// where a click goes when the sender is gone (the `x-neri-open` hint): a web address or a file of the person's own
    pub open: String,
}

/// how long a snooze lasts for the button that was pressed: left 10 minutes, right 1 hour, middle until 9:00 tomorrow (`hour`, `min`, `sec`
/// are the local time now); the text of the toast that confirms it follows the same choice
pub fn snooze_secs(button: u32, hour: u32, min: u32, sec: u32) -> u64 {
    match button {
        0x111 => 3600,
        0x112 => {
            let since_midnight = (hour * 3600 + min * 60 + sec) as u64;
            86_400 - since_midnight + 9 * 3600
        }
        _ => 600,
    }
}

/// the glyph of a notification without an icon of its own, by what it is: a download or copy with progress, mail, chat, the calendar, an
/// urgent one, otherwise the bell (a family of kinds in one accent, never a rainbow)
pub fn kind_icon(n: &Note) -> &'static str {
    let app = n.app.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| app.contains(x));
    if n.critical {
        "warning"
    } else if n.progress.is_some() || has(&["download", "steam", "transmission", "qbittorrent"]) {
        "download"
    } else if has(&["mail", "thunderbird", "evolution", "geary"]) {
        "mail"
    } else if has(&["telegram", "signal", "discord", "element", "slack", "whatsapp", "message", "chat", "matrix"]) {
        "chat"
    } else if has(&["calendar", "reminder", "alarm"]) {
        "cal"
    } else {
        "bell"
    }
}

/// the clock time a snooze of `secs` ends at, as "18:45" (`hour`, `min`, `sec` are the local time now)
pub fn snooze_until(hour: u32, min: u32, sec: u32, secs: u64) -> String {
    let t = (hour as u64 * 3600 + min as u64 * 60 + sec as u64 + secs) % 86_400;
    format!("{:02}:{:02}", t / 3600, t / 60 % 60)
}

/// whether the card of a notification is on the screen under the island, or only its pill. One rule for every look with an island:
/// - `card`: long messages drop at once (the old way), short ones are a pill
/// - `both`: the same, and any message drops when the pointer is on the pill
/// - `pill` (default): only a pill; the card drops on hover or click (`expanded`), or at once for an urgent message or an app marked
///   "always drop", unless the moment is quiet (typing, full screen, a game): then it waits as a pill
pub fn card_shows(style: &str, rich: bool, critical: bool, always: bool, expanded: bool, quiet: bool) -> bool {
    match style {
        "card" => rich,
        "both" => rich || expanded,
        _ => expanded || ((critical || always) && !quiet),
    }
}

/// the same rule for one note, from the state (the card sizes, draws and counts use this one, so they never disagree)
pub fn card_visible(st: &State, n: &Note) -> bool {
    let s = &st.set;
    let quiet = s.notif_quiet && (st.field_focus.is_some() || st.game.fullscreen || st.game.game || dnd_on(s));
    let expanded = st.notifs.expanded && s.notif_drop_on != "never";
    // the card whose reply field is open stays a card, wherever the pointer goes
    st.notifs.replying == Some(n.id) || card_shows(&s.notif_style, crate::island::rich(n), n.critical, is_muted(&s.notif_always_drop, &n.app), expanded, quiet)
}

/// what the copy button puts on the clipboard: the title, then the text under it
pub fn copy_text(n: &Note) -> String {
    if n.body.is_empty() { n.summary.clone() } else { format!("{}\n{}", n.summary, n.body) }
}

/// how long a click waits for its activation token before the action goes out without one
pub const TOKEN_WAIT_MS: u128 = 800;

/// how long the pointer may be away from the pill and its card before the card folds back
pub const PILL_GRACE_MS: u64 = 400;

/// a snoozed card and when it comes back
pub type Snoozed = (Instant, Note);

#[derive(Default)]
pub struct Notifs {
    /// the card whose inline reply field is open, and whether the keyboard is on it (the surface asks for it only then)
    pub replying: Option<u32>,
    /// the history row of the bar card that shows its details (the tiny arrow on the row), by id
    pub detail: Option<u32>,
    pub reply_focus: bool,
    pub popups: Vec<u32>,
    pub history: Vec<Note>,
    pub hover: bool,
    /// the pointer is on the island's pill (set by its drawing): time stands still and the card may drop
    pub pill_hover: bool,
    /// the card is dropped from the pill (hover or click) and since when the pointer has been away from both
    pub expanded: bool,
    pub away_since: Option<Instant>,
    last: Option<Instant>,
    /// карточки, которые уходят (анимация закрытия): id и с какого мгновения
    pub leaving: Vec<(u32, Instant)>,
    /// сколько длится уход, с; 0 — карточка пропадает сразу (prefs: настройки → анимации)
    pub leave_s: f32,
    /// убранное рукой (очистить, ×): вернётся отменой (Super+Z) в течение UNDO_S
    pub undo: Option<(Instant, Vec<Note>)>,
    /// отложенные («напомнить позже»): когда вернуть и что
    pub snoozed: Vec<Snoozed>,
    /// пришло, пока центр был закрыт: число на колокольчике (notifcentre.rs)
    pub unread: u32,
    /// a long stack shows every card (the chip "and N more" was pressed), not just the newest few
    pub more: bool,
}

/// сколько секунд убранное можно вернуть
pub const UNDO_S: u64 = 90;

impl Notifs {
    /// when the clock of the visible cards last ticked (the remaining-time line of a card is drawn from it)
    pub fn last_tick(&self) -> Option<Instant> {
        self.last
    }

    /// убрать из истории и запомнить для отмены; ничего не убрали — прежняя отмена остаётся
    pub fn take_for_undo(&mut self, pick: impl Fn(&Note) -> bool) -> usize {
        let (gone, keep): (Vec<Note>, Vec<Note>) = std::mem::take(&mut self.history).into_iter().partition(|n| pick(n));
        self.history = keep;
        let n = gone.len();
        if n > 0 {
            for g in &gone {
                self.popups.retain(|x| *x != g.id);
                self.leaving.retain(|x| x.0 != g.id);
                // the lists that showed it close its place instead of snapping shut (listfx)
                crate::listfx::vanish(g.id as u64);
            }
            // несколько × подряд — одна отмена; давнее убранное остаётся в прошлом
            match &mut self.undo {
                Some((at, v)) if at.elapsed().as_secs() < 3 => {
                    v.extend(gone);
                    *at = Instant::now();
                }
                _ => self.undo = Some((Instant::now(), gone)),
            }
        }
        n
    }

    /// «напомнить позже»: карточка уходит с экрана и из истории и возвращается через `secs` с; false, если такой нет
    pub fn snooze(&mut self, id: u32, secs: u64) -> bool {
        let Some(i) = self.history.iter().position(|n| n.id == id) else { return false };
        let note = self.history.remove(i);
        crate::listfx::vanish(id as u64);
        self.popups.retain(|x| *x != id);
        self.leaving.retain(|x| x.0 != id);
        self.snoozed.retain(|(_, n)| n.id != id);
        self.snoozed.push((Instant::now() + std::time::Duration::from_secs(secs), note));
        true
    }

    /// отложенные, чей срок вышел к `now`: они вынуты из списка (вернуть их — дело вызывающего)
    pub fn wake_due(&mut self, now: Instant) -> Vec<Note> {
        let (due, later): (Vec<Snoozed>, Vec<Snoozed>) = std::mem::take(&mut self.snoozed).into_iter().partition(|(at, _)| *at <= now);
        self.snoozed = later;
        due.into_iter().map(|(_, n)| n).collect()
    }

    /// вернуть убранное последним (если не прошло UNDO_S): в историю, на прежние места по времени прихода; сколько вернулось
    pub fn restore(&mut self, cap: usize) -> usize {
        let Some((at, notes)) = self.undo.take() else { return 0 };
        if at.elapsed().as_secs() > UNDO_S {
            return 0;
        }
        let n = notes.len();
        for note in notes {
            if !self.history.iter().any(|x| x.id == note.id) {
                self.history.push(note);
            }
        }
        self.history.sort_by_key(|x| std::cmp::Reverse(x.born));
        self.history.truncate(cap);
        n
    }

    /// принять уведомление: повтор схлопывается в одну карточку с ×N, замена по тому же id обновляет на месте,
    /// история обрезается, а карточка (если `show`) встаёт первой среди всплывающих
    pub fn add(&mut self, mut note: Note, cap: usize, show: bool, max_popups: usize) {
        let id = note.id;
        if !self.history.iter().any(|x| x.id == id) {
            if let Some((old, c)) = self.history.iter().find(|x| same_message(x, &note)).map(|x| (x.id, x.count)) {
                note.count = c + 1;
                self.remove(old, true);
            }
        }
        if let Some(x) = self.history.iter_mut().find(|x| x.id == id) {
            // замена (replaces_id): обновить на месте, без нового въезда
            let born = x.born;
            *x = note;
            x.born = born;
        } else {
            self.history.insert(0, note);
            self.history.truncate(cap);
        }
        if show {
            self.popups.retain(|x| *x != id);
            self.leaving.retain(|x| x.0 != id);
            self.popups.insert(0, id);
            // лишние уходят в историю
            self.popups.truncate(max_popups);
            self.resume();
        }
    }

    pub fn get(&self, id: u32) -> Option<&Note> {
        self.history.iter().find(|n| n.id == id)
    }
    pub fn remove(&mut self, id: u32, from_history: bool) {
        // из истории — сразу (рисовать уже нечего), иначе карточка сперва уходит
        if self.leave_s > 0.0 && !from_history && self.popups.contains(&id) {
            if !self.leaving.iter().any(|x| x.0 == id) {
                self.leaving.push((id, Instant::now()));
            }
        } else {
            self.popups.retain(|x| *x != id);
            self.leaving.retain(|x| x.0 != id);
        }
        if from_history {
            self.history.retain(|n| n.id != id);
            crate::listfx::vanish(id as u64);
        }
    }
    /// с какого мгновения карточка уходит
    pub fn leaving_since(&self, id: u32) -> Option<Instant> {
        self.leaving.iter().find(|x| x.0 == id).map(|x| x.1)
    }
    pub fn resume(&mut self) {
        self.last = Some(Instant::now());
    }
}

/// сколько уходит карточка, с (0 — сразу): закрытие группы «уведомления»
/// запись подходит под запрос: каждое слово запроса есть в программе, заголовке или тексте (без регистра, ё=е, чужая раскладка)
pub fn matches_query(n: &Note, q: &str) -> bool {
    let hay = crate::searchfold::fold(&format!("{} {} {}", n.app, n.summary, n.body));
    q.split_whitespace().all(|w| hay.contains(&crate::searchfold::fold(w)))
}

/// ключ группы в истории: программа без регистра; без имени — «система»
pub fn group_key(app: &str) -> String {
    if app.trim().is_empty() {
        "система".to_string() // i18n-ok
    } else {
        app.to_lowercase()
    }
}

/// история по программам: группы в порядке самого свежего уведомления, внутри — индексы в порядке истории (свежие первыми)
pub fn groups(history: &[Note]) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = vec![];
    for (i, n) in history.iter().enumerate() {
        let k = group_key(&n.app);
        match out.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1.push(i),
            None => out.push((k, vec![i])),
        }
    }
    out
}

/// «не беспокоить» в этот момент (переключатель или расписание): то, что показывают значки и по чему решают, всплывать ли карточке
pub fn dnd_on(s: &crate::config::Settings) -> bool {
    s.dnd_at(neri_px::time::local_now().hour)
}

pub fn leave_s(s: &crate::config::Settings) -> f32 {
    let on = s.anim() && s.anim_close && s.reveal_for("notifs", true) != "none";
    if on { s.anim_ms("notifs") * 0.7 / 1000.0 } else { 0.0 }
}

/// кнопки действий по строкам: жадно, пока строка вмещается в `avail` (между кнопками `gap`); кнопка шире строки стоит одна
/// (при рисовании её подпись обрезается). Возвращает индексы кнопок по строкам. Высота карточки и рисование считают одним этим
pub fn pack_actions(widths: &[i32], avail: i32, gap: i32) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = vec![];
    let mut used = 0;
    for (i, w) in widths.iter().enumerate() {
        let w = (*w).min(avail.max(1));
        match rows.last_mut() {
            Some(row) if used + gap + w <= avail => {
                row.push(i);
                used += gap + w;
            }
            _ => {
                rows.push(vec![i]);
                used = w;
            }
        }
    }
    rows
}

const ACT_H: i32 = 22;
const ACT_GAP: i32 = 6;

/// ширины кнопок действий карточки (подпись по языку интерфейса + поля), `default` — это щелчок по карточке, кнопки у него нет
fn action_widths(f: &mut font::Fonts, n: &Note) -> Vec<i32> {
    n.actions.iter().filter(|a| a.0 != "default").map(|a| f.width(PX, crate::i18n::tr(&a.1)) + 20).collect()
}

/// высота карточки
fn card_h(ui_f: &mut font::Fonts, n: &Note) -> i32 {
    let (iw, ih) = n.image.as_deref().map(img_size).unwrap_or((0, 0));
    let tw = W - 24 - if iw > 0 { iw + 10 } else { 0 };
    let mut h = 18 + 6;
    let mut body = ui_f.wrap_height(PX, &n.summary, tw, 2);
    if !n.body.is_empty() {
        body += 3 + ui_f.wrap_height(PX, &n.body, tw, 3);
    }
    h += body.max(ih);
    if n.progress.is_some() {
        h += 16;
    }
    let rows = pack_actions(&action_widths(ui_f, n), W - 24, ACT_GAP).len() as i32;
    if rows > 0 {
        h += 6 + rows * ACT_H + (rows - 1) * ACT_GAP;
    }
    h + 16
}

pub fn size(st: &State, f: &mut font::Fonts) -> (i32, i32) {
    if crate::orbitkit::on(st) {
        return crate::toast::size(st, f);
    }
    let mut h = 0;
    let island = crate::island::on(st);
    for id in &st.notifs.popups {
        if let Some(n) = st.notifs.get(*id) {
            // остров: короткие уведомления — таблетка в баре, карточкой висят только те, где есть что показать
            if island && !card_visible(st, n) {
                continue;
            }
            h += card_h(f, n) + 8;
        }
    }
    (if island { W + 16 } else { W + 56 }, h.max(1) + 8)
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, _h: i32) {
    if crate::orbitkit::on(st) {
        return crate::toast::draw(ui, st, w);
    }
    let t = ui.t;
    let mut y = 0;
    let island = crate::island::on(st);
    let low = crate::bar::low(&st.set);
    // остров: все карточки стопки одной ширины (по самой широкой), иначе стопка ступенчатая и неровная
    let island_cw = if island {
        let rich: Vec<&Note> = st.notifs.popups.iter().filter_map(|id| st.notifs.get(*id)).filter(|n| card_visible(st, n)).collect();
        rich.iter().map(|n| island_w(ui.f, n)).max().unwrap_or(0)
    } else {
        0
    };
    for id in &st.notifs.popups {
        let Some(n) = st.notifs.get(*id) else { continue };
        if island && !card_visible(st, n) {
            continue;
        }
        let ch = card_h(ui.f, n);
        // въезд справа ступенями по 8 px и проявление узором группы «уведомления»; уход — наоборот
        let leaving = st.notifs.leaving_since(n.id);
        let style = st.set.reveal_for("notifs", leaving.is_some());
        let k = if !st.set.anim() || style == "none" {
            if leaving.is_some() { 0.0 } else { 1.0 }
        } else if let Some(at) = leaving {
            let t = (at.elapsed().as_secs_f32() / st.notifs.leave_s.max(0.01)).min(1.0);
            1.0 - t * t
        } else {
            (n.born.elapsed().as_secs_f32() * 1000.0 / st.set.anim_ms("notifs")).min(1.0)
        };
        let step = (k * 4.0).ceil() / 4.0;
        if k < 1.0 {
            ui.anim = true;
        }
        let moves = st.set.anims.get("notifs").is_none_or(|a| a.motion);
        let x0 = if moves { 48 - ((step * 48.0 / 8.0).round() as i32) * 8 + 4 } else { 4 };
        let pixel = !matches!(style, "fade" | "none");
        ui.cv.opacity = if pixel { (0.35 + 0.65 * k).min(1.0) } else { step };
        let z0 = ui.zones.len();
        let cw = if island { island_cw } else { W };
        // остров: карточка висит на баре, вплотную; раскрывается от бара вниз (у нижнего бара — вверх)
        let e = 1.0 - (1.0 - k) * (1.0 - k);
        let r = if island { R::new((w - cw) / 2, y, cw, ch) } else { R::new(x0, y, W, ch) };
        let vis = if island {
            let vh = ((ch as f32 * (0.35 + 0.65 * e)).ceil() as i32).min(ch);
            if low { R::new(r.x, r.bottom() - vh, r.w, vh) } else { R::new(r.x, r.y, r.w, vh) }
        } else {
            r
        };
        let hov = ui.hover(r);
        let edge = if n.critical { t.ember } else if hov { t.red } else { t.border };
        if island {
            // плоская сторона — у бара, скруглена дальняя; плашка бара и карточка читаются одной фигурой
            ui.cv.push_clip(vis);
            let (rt, rb) = if low { (14, 0) } else { (0, 14) };
            pill2(ui, r, rt, rb, t.glass_panel(), edge);
            // the flat side sits on the bar: its border row would cut into the bar, so the card joins the bar plate without a seam
            if !low {
                ui.cv.fill(R::new(r.x + 1, r.y, r.w - 2, 1), t.glass_panel());
            }
        } else {
            // срочное уведомление сохраняет свою яркую рамку; обычные — как у бара
            if n.critical || !(crate::notifcentre::paint(ui, st, r) || crate::bar::follow_plate(ui, st, r)) {
                ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), edge).shadow(4));
            }
            ui.cv.fill(R::new(r.x + 2, r.y + 2, 3, r.h - 4), if n.critical { t.ember } else { t.red });
        }
        if !n.critical && n.life > 0.0 {
            // остаток — по часам, а не по тику (100 мс): полоса идёт шагами по 2 px каждый кадр;
            // под курсором время стоит, и перерисовывать нечего
            let ticking = !st.notifs.hover && !st.notifs.pill_hover;
            let left = n.left - if ticking { st.notifs.last.map(|l| l.elapsed().as_secs_f32()).unwrap_or(0.0) } else { 0.0 };
            // round corners: the bar starts where the arc of the card has come down to the straight edge and ends in round caps (it used to
            // start inside the arc and stick its square end out over the border)
            let round = ui.cv.style.corners == neri_px::style::Corners::Round;
            let inset = if island || round { 14 } else { 5 };
            let span = r.w - 2 * inset;
            let lw = ((span as f32 * (left / n.life).clamp(0.0, 1.0)) / 2.0).round() as i32 * 2;
            let bar = R::new(r.x + inset, r.bottom() - 4, lw.min(span), 2);
            if round {
                ui.cv.rounded(bar, 1, t.red.fade(0.6));
            } else {
                ui.cv.fill(bar, t.red.fade(0.6));
            }
            if ticking {
                ui.anim = true;
            }
        }
        ui.zone(r, Act::NotifClick(n.id), Cur::Pointer);
        if island {
            // ширина как у карточки (cw - 24): перенос строк тот же, по которому посчитана высота
            draw_card(ui, n, R::new(r.x + 14, r.y + 8, cw - 24, r.h - 16), true);
            ui.cv.pop_clip();
        } else {
            draw_card(ui, n, R::new(r.x + 14, r.y + 8, r.w - 24, r.h - 16), true);
        }
        if pixel && k < 1.0 && !island {
            ui.cv.dissolve_rect_as(R::new(r.x - 4, r.y - 4, r.w + 12, r.h + 12), k, 2, neri_px::gfx::Reveal::from_id(style), st.set.reveal_grain);
        }
        // уходящая карточка уже не ловит нажатий
        if leaving.is_some() {
            ui.zones.truncate(z0);
        }
        y += ch + 8;
    }
    ui.cv.opacity = 1.0;
}

/// содержимое карточки (и в истории внутри календаря)
pub fn draw_card(ui: &mut Ui, n: &Note, r: R, close: bool) {
    let t = ui.t;
    let mut x = r.x;
    if !n.icon.is_empty() {
        let icon = n.icon.clone();
        ui.app_icon(&icon, x, r.y + 1, 16, 1.0);
        x += 22;
    }
    let app = if n.app.is_empty() { "система".to_string() } else { n.app.to_lowercase() };
    let aw = ui.text_in(PX, R::new(x, r.y, r.w / 2, 18), &app, if n.critical { t.ember } else if t.plate_floor > 0.0 && neri_px::style::current() == neri_px::style::Style::ORBIT { crate::widgets::readable(t.red, crate::gfx::C(0xff00_0000 | (t.bg.0 & 0x00ff_ffff)).lerp(crate::bar::worst_backdrop(&t), 1.0 - crate::theme::SCRIM_FLOOR), 7.5) } else { t.red });
    let tw = ui.text_in(PX, R::new(x + aw + 8, r.y, 60, 18), &n.time, t.text_faint);
    if n.count > 1 {
        ui.text_in(PX, R::new(x + aw + 8 + tw + 8, r.y, 50, 18), &format!("×{}", n.count), t.red);
    }
    if close {
        ui.button(R::new(r.right() - 18, r.y, 18, 18), "", "close", Tone::Ghost, false, true, Act::NotifDel(n.id));
        ui.button(R::new(r.right() - 40, r.y, 18, 18), "", "clock", Tone::Ghost, false, true, Act::NotifSnooze(n.id));
    }
    let mut y = r.y + 24;
    let mut tx = r.x;
    let (iw, ih) = n.image.as_deref().map(img_size).unwrap_or((0, 0));
    if let Some(img) = &n.image {
        if (iw, ih) == (img.w, img.h) {
            ui.cv.image(img, r.x, y, 1.0);
        } else {
            ui.cv.image_scaled(img, R::new(r.x, y, iw, ih), 1.0);
        }
        tx += iw + 10;
    }
    let tw = r.right() - tx;
    y += ui.wrap(PX, R::new(tx, y, tw, 40), &n.summary, t.text, 2);
    if !n.body.is_empty() {
        y += 3;
        y += ui.wrap(PX, R::new(tx, y, tw, 80), &n.body, t.text_dim, 3);
    }
    y = y.max(r.y + 24 + ih);
    // для чтеца с экрана: карточка — заголовок с текстом
    ui.note(neri_px::a11y::Role::Heading, &n.summary, &n.body, r, false, false, true, 0.0);
    if let Some(p) = n.progress {
        // ход дела: полоса и число справа
        y += 6;
        let pct = format!("{p}%");
        let lw = ui.w(PX, "100%") + 6;
        let bar = R::new(r.x, y + 1, r.w - lw - 6, 8);
        ui.cv.fill(bar, t.bg.alpha(0.7));
        ui.cv.outline(bar, t.border, 1);
        ui.cv.fill(R::new(bar.x + 1, bar.y + 1, (bar.w - 2) * p as i32 / 100, bar.h - 2), if n.critical { t.ember } else { t.red });
        ui.text_right(PX, R::new(r.right() - lw, y - 4, lw, 18), &pct, t.text_dim);
        y += 10;
    }
    let acts: Vec<&(String, String)> = n.actions.iter().filter(|a| a.0 != "default").collect();
    if !acts.is_empty() {
        y += 6;
        let widths: Vec<i32> = acts.iter().map(|(_, label)| ui.w(PX, label) + 20).collect();
        // кнопки встают в столько строк, сколько нужно, и не выходят за край карточки; подпись шире карточки обрезается
        for row in pack_actions(&widths, r.w, ACT_GAP) {
            let mut ax = r.x;
            for i in row {
                let (k, label) = acts[i];
                let bw = widths[i].min(r.w);
                let shown = if widths[i] > bw { ui.f.elide(PX, crate::i18n::tr(label), bw - 20) } else { label.clone() };
                ui.button(R::new(ax, y, bw, ACT_H), &shown, "", Tone::Plain, false, true, Act::NotifAction(n.id, k.clone()));
                ax += bw + ACT_GAP;
            }
            y += ACT_H + ACT_GAP;
        }
    }
}

/// заглушена ли программа: в списке настроек (через запятую, без учёта регистра и пробелов по краям)
pub fn is_muted(list: &str, app: &str) -> bool {
    let app = app.trim();
    !app.is_empty() && list.split(',').map(str::trim).any(|x| !x.is_empty() && x.eq_ignore_ascii_case(app))
}

/// то же самое сообщение: отправитель, заголовок и текст совпадают, и прошлое пришло не больше двух минут назад
pub fn same_message(old: &Note, new: &Note) -> bool {
    old.id != new.id && old.app == new.app && old.summary == new.summary && old.body == new.body && old.born.elapsed().as_secs() < 120
}

/// ширина карточки-острова: по самому длинному, что в ней есть (шапка, строки текста, кнопки, картинка), не уже
/// 260 и не шире W; перенос строк считается по полной ширине, так что сужение его не меняет
fn island_w(f: &mut font::Fonts, n: &Note) -> i32 {
    let (iw, _) = n.image.as_deref().map(img_size).unwrap_or((0, 0));
    let img = if iw > 0 { iw + 10 } else { 0 };
    let tw = W - 24 - img;
    let app = if n.app.is_empty() { "система".to_string() } else { n.app.to_lowercase() };
    let head = if n.icon.is_empty() { 0 } else { 22 } + f.width(PX, &app) + 8 + f.width(PX, &n.time).min(60) + 24 + if n.count > 1 { 44 } else { 0 };
    let mut text = 0;
    for l in f.wrap(PX, &n.summary, tw, 2) {
        text = text.max(f.width(PX, &l));
    }
    for l in f.wrap(PX, &n.body, tw, 3) {
        text = text.max(f.width(PX, &l));
    }
    // кнопки больше не обязаны уместиться в одну строку: шире карточки они всё равно перенесутся
    let acts: i32 = n.actions.iter().filter(|a| a.0 != "default").map(|a| f.width(PX, crate::i18n::tr(&a.1)) + 26).sum();
    ((text + img).max(head).max(acts) + 32).clamp(260, W)
}

/// плашка с разными радиусами сверху (`rt`) и снизу (`rb`): строки с отступом по окружности (ступени в пиксель, как всё
/// в Neri), заливка и тонкая кромка. Радиус 0 со стороны бара — плоский край, кромки там нет
pub fn pill2(ui: &mut Ui, r: R, rt: i32, rb: i32, fill: crate::gfx::C, edge: crate::gfx::C) {
    // форма углов — из темы, как у всех панелей: скругление — капсула, фаска — пиксельная лесенка (до 5 px), прямые — коробка.
    // Остров раньше всегда был гладкой капсулой и выбивался из пиксельного вида
    use neri_px::style::Corners;
    let spans = match ui.cv.style.corners {
        Corners::Round => round_spans(r.h, rt, rb),
        Corners::Notch => chamfer_spans(r.h, rt.min(CHAMFER), rb.min(CHAMFER)),
        Corners::Square => vec![(0, 0); r.h.max(0) as usize],
    };
    for (dy, (a, b)) in spans.iter().enumerate() {
        ui.cv.fill(R::new(r.x + a, r.y + dy as i32, r.w - a - b, 1), fill);
    }
    for (dy, (a, b)) in spans.iter().enumerate() {
        let y = r.y + dy as i32;
        let top = dy < spans.len() / 2;
        let first = dy == 0 && rt > 0;
        let last = dy + 1 == spans.len() && rb > 0;
        // кромка: на круглом крае первой/последней строки — вся длина, дальше — ровно столько, сколько ступенька
        if first || last {
            ui.cv.fill(R::new(r.x + a, y, r.w - a - b, 1), edge);
            continue;
        }
        let near = if top && dy > 0 { spans[dy - 1] } else if !top && dy + 1 < spans.len() { spans[dy + 1] } else { (*a, *b) };
        let (w_l, w_r) = ((near.0 - a).max(1), (near.1 - b).max(1));
        ui.cv.fill(R::new(r.x + a, y, w_l, 1), edge);
        ui.cv.fill(R::new(r.right() - b - w_r, y, w_r, 1), edge);
    }
}

/// круглая со всех сторон плашка
pub fn pill(ui: &mut Ui, r: R, rad: i32, fill: crate::gfx::C, edge: crate::gfx::C) {
    pill2(ui, r, rad, rad, fill, edge)
}

/// самая крупная фаска плашки в пиксельной теме
const CHAMFER: i32 = 5;

/// отступы для плашки с фасками: на `rt` верхних строках отступ убывает на пиксель на строку (45°, лесенка), так же снизу
pub fn chamfer_spans(h: i32, rt: i32, rb: i32) -> Vec<(i32, i32)> {
    let (rt, rb) = (rt.clamp(0, h / 2), rb.clamp(0, h / 2));
    (0..h)
        .map(|dy| {
            let i = if dy < rt { rt - dy } else if dy >= h - rb { rb - (h - 1 - dy) } else { 0 };
            (i, i)
        })
        .collect()
}

/// отступы слева и справа для каждой строки плашки высотой `h` с радиусами `rt` сверху и `rb` снизу
pub fn round_spans(h: i32, rt: i32, rb: i32) -> Vec<(i32, i32)> {
    let (rt, rb) = (rt.clamp(0, h / 2), rb.clamp(0, h / 2));
    let inset = |rad: i32, d: i32| if d <= 0 || rad == 0 { 0 } else { rad - (((rad * rad - (d - 1) * (d - 1)) as f32).sqrt().floor() as i32).clamp(0, rad) };
    (0..h)
        .map(|dy| {
            let i = if dy < rt { inset(rt, rt - dy) } else if dy >= h - rb { inset(rb, dy - (h - rb - 1)) } else { 0 };
            (i, i)
        })
        .collect()
}

pub fn draw_osd(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if crate::orbitkit::on(st) {
        return crate::osd::draw(ui, st, w, h);
    }
    let t = ui.t;
    let Some((kind, _)) = st.osd else { return };
    let fr = R::new(0, 0, w - 8, 56);
    if !crate::bar::follow_plate(ui, st, fr) {
        ui.cv.pxbox(fr, &BoxStyle::new(t.glass_panel(), t.border).shadow(4));
    }
    if kind == "volume" {
        let a = &st.audio;
        ui.cv.icon(if a.muted { "mute" } else { "speaker" }, 12, 11, 2, t.red);
        ui.text_in(PX, R::new(34, 8, 100, 20), "звук", t.text_dim);
        let v = if a.muted { "тишина".to_string() } else { format!("{}%", (a.volume * 100.0).round()) };
        ui.text_right(PX, R::new(12, 8, fr.w - 24, 20), &v, if a.muted { t.text_faint } else { t.text });
        ui.cv.gauge(R::new(12, 34, fr.w - 24, 10), 20, if a.muted { 0.0 } else { a.volume as f32 }, if a.volume > 1.0 { t.ember } else { t.red }, t.surface_hi.lerp(t.border, 0.45), 2);
    } else if kind == "bright" {
        let v = st.bright.unwrap_or(0.0);
        ui.cv.icon("sun", 12, 11, 2, t.red);
        ui.text_in(PX, R::new(34, 8, 120, 20), "яркость", t.text_dim);
        ui.text_right(PX, R::new(12, 8, fr.w - 24, 20), &format!("{}%", (v * 100.0).round()), t.text);
        ui.cv.gauge(R::new(12, 34, fr.w - 24, 10), 20, v, t.red, t.surface_hi.lerp(t.border, 0.45), 2);
    } else if kind == "curtain" {
        let on = st.curtain.is_some();
        ui.cv.icon(if on { "lock" } else { "eye" }, 12, 11, 2, t.red);
        ui.text_in(PX, R::new(34, 8, fr.w - 46, 20), if on { "экран скрыт в трансляции" } else { "экран снова виден" }, t.text);
        ui.text_in(PX, R::new(12, 32, fr.w - 24, 18), if on { "зрители видят шторку, ты — экран" } else { "трансляция показывает рабочий стол" }, t.text_faint);
    } else {
        let b = R::new(10, 12, 44, 32);
        ui.cv.pxbox(b, &BoxStyle::new(t.red, t.ember).bevel(true));
        ui.text_center(font::PX24, b, &st.niri.kb_short(), t.on_accent);
        let name = st.niri.kb_names.get(st.niri.kb_idx).cloned().unwrap_or_default();
        ui.text_in(PX, R::new(66, 10, fr.w - 76, 20), &name, t.text);
        let mut x = 66;
        for i in 0..st.niri.kb_names.len() {
            let on = i == st.niri.kb_idx;
            ui.cv.fill(R::new(x, 36, if on { 16 } else { 8 }, 4), if on { t.red } else { t.border });
            x += if on { 20 } else { 12 };
        }
    }
}

impl App {
    pub fn on_notif(&mut self, n: Incoming) {
        let tm = local_now();
        let critical = n.urgency >= 2;
        let life = if n.timeout > 0 { n.timeout as f32 / 1000.0 } else { self.st.set.notif_timeout as f32 };
        let note = Note {
            id: n.id,
            app: n.app,
            icon: n.icon,
            summary: n.summary,
            body: n.body,
            actions: n.actions,
            critical,
            image: n.image.filter(|_| self.st.set.notif_images).map(Rc::new),
            born: Instant::now(),
            time: format!("{:02}:{:02}", tm.hour, tm.min),
            life,
            left: life,
            count: 1,
            progress: n.progress,
            entry: n.entry,
            open: n.open,
        };
        let quiet = self.quiet();
        let muted = is_muted(&self.st.set.notif_muted, &note.app);
        // calm queue: a low-urgency message with no progress goes to the history without a pill or a card (the island only)
        let calm = self.st.set.island && self.st.set.island_calm && n.urgency == 0 && note.progress.is_none();
        let show = ((!quiet && !muted) || critical) && !self.st.locked && !calm;
        let (cap, max) = (self.st.set.notif_history.clamp(10, 500) as usize, self.st.set.notif_max.clamp(1, 8) as usize);
        self.st.notifs.add(note, cap, show, max);
        if self.st.popup.as_ref().is_none_or(|p| p.kind != "cal") {
            self.st.notifs.unread = self.st.notifs.unread.saturating_add(1);
        }
        self.sync_notifs();
        self.dirty(&SKind::Bar);
        self.dirty(&SKind::Popup);
    }

    /// таймер: жизнь карточек; true — что-то истекло
    pub fn notif_tick(&mut self) -> bool {
        // a snoozed card whose time has come is shown again as a new one
        let due = self.st.notifs.wake_due(Instant::now());
        if !due.is_empty() {
            let (cap, max) = (self.st.set.notif_history.clamp(10, 500) as usize, self.st.set.notif_max.max(1) as usize);
            for mut n in due {
                n.born = Instant::now();
                n.left = n.life;
                self.st.notifs.add(n, cap, true, max);
            }
            self.sync_notifs();
        }
        let ns = &mut self.st.notifs;
        if ns.popups.is_empty() {
            ns.last = None;
            return false;
        }
        let now = Instant::now();
        let dt = ns.last.map(|l| now.duration_since(l).as_secs_f32()).unwrap_or(0.0);
        ns.last = Some(now);
        let mut gone = vec![];
        // ушедшие до конца — из стопки
        let left: Vec<u32> = ns.leaving.iter().filter(|x| x.1.elapsed().as_secs_f32() >= ns.leave_s).map(|x| x.0).collect();
        let shrunk = !left.is_empty();
        for id in left {
            ns.popups.retain(|x| *x != id);
            ns.leaving.retain(|x| x.0 != id);
        }
        if !ns.hover && !ns.pill_hover {
            for id in ns.popups.clone() {
                if ns.leaving.iter().any(|x| x.0 == id) {
                    continue;
                }
                if let Some(n) = ns.history.iter_mut().find(|n| n.id == id) {
                    // a card with its reply field open does not run out of time while the person types
                    if n.critical || (ns.replying == Some(id) && ns.reply_focus) {
                        continue;
                    }
                    n.left -= dt;
                    if n.left <= 0.0 {
                        gone.push(id);
                    }
                }
            }
        }
        for id in &gone {
            ns.remove(*id, false);
            crate::dbus::notif_closed(*id, 1);
        }
        let changed = shrunk || (!gone.is_empty() && ns.leave_s <= 0.0);
        // уход идёт, пока что-то в `leaving`: таблетка острова рисуется баром, и его нужно перерисовывать, иначе она висит во всю ширину
        // до самого исчезновения (сквозная проверка показала именно это)
        let leaving_now = !ns.leaving.is_empty() || !gone.is_empty();
        self.dirty(&SKind::Notifs);
        if leaving_now {
            self.dirty(&SKind::Bar);
        }
        changed
    }

    /// карточки на своём месте (notifPos): у края, с отступом 10; исключённые зоны бара и дока
    /// niri учитывает сам (exclusive 0), поэтому сверху — под баром, снизу — над доком
    fn notif_place(&self, out: &str, sw: i32) -> (Anchor, (i32, i32, i32, i32)) {
        // от края — notifOffset; бар niri сам вычитает (исключительная зона), карточки — под ним
        let o = self.st.set.num("notif_offset");
        if crate::island::side(&self.st) {
            // beside a vertical rail: flush on its inner edge, a little under its top end; the surface ignores the exclusive zones (-1) so the
            // margins below are measured from the screen edge
            if let Some(br) = self.bar_rect(out) {
                let (ow, oh) = self.output_size(out);
                let left = self.st.set.bar_pos == "left";
                let (top, inset) = crate::island::side_place(br, left, (ow, oh), (sw, 0), false);
                return if left { (Anchor::TOP | Anchor::LEFT, (top, 0, 0, inset)) } else { (Anchor::TOP | Anchor::RIGHT, (top, inset, 0, 0)) };
            }
        }
        if crate::island::on(&self.st) {
            // остров: карточка висит на баре, вплотную, по его середине (у нижнего бара — над ним)
            if let Some(br) = self.bar_rect(out) {
                let (ow, oh) = self.output_size(out);
                let (bt, _, bb, _) = self.bar_reserve(out);
                // the shared anchor rule (anchor.rs): centred on the bar, flush on its inner side, never off the screen
                let edge = crate::anchor::Edge::of(&self.st.set.bar_pos);
                let left = crate::anchor::resolve(crate::anchor::Anchor { rect: br, edge, out: (ow, oh) }, sw, 1, 14, false).rect.x;
                return if crate::bar::low(&self.st.set) {
                    (Anchor::BOTTOM | Anchor::LEFT, (0, 0, bb - (oh - br.y), left))
                } else {
                    (Anchor::TOP | Anchor::LEFT, (br.bottom() - bt, 0, 0, left))
                };
            }
        }
        match self.st.set.notif_pos.as_str() {
            "top-left" => (Anchor::TOP | Anchor::LEFT, (o, 0, 0, 6)),
            "top" => (Anchor::TOP, (o, 0, 0, 0)),
            "bottom-right" => (Anchor::BOTTOM | Anchor::RIGHT, (0, 6, o, 0)),
            "bottom-left" => (Anchor::BOTTOM | Anchor::LEFT, (0, 0, o, 6)),
            "bottom" => (Anchor::BOTTOM, (0, 0, o, 0)),
            _ => (Anchor::TOP | Anchor::RIGHT, (o, 6, 0, 0)),
        }
    }

    /// место или отступ карточек (OSD) поменялись: поверхность — заново, якорь layer-shell на лету
    /// не меняется
    pub fn renew_notif(&mut self, kind: SKind) {
        for id in self.find(&kind) {
            self.destroy(id);
        }
        if kind == SKind::Notifs {
            self.sync_notifs();
        }
    }

    pub fn sync_notifs(&mut self) {
        let island = crate::island::on(&self.st);
        let shown = self.st.notifs.popups.iter().filter(|id| !island || self.st.notifs.get(**id).is_some_and(|n| card_visible(&self.st, n))).count();
        if island {
            // таблетка в баре следует за списком: перерисовать бар
            self.dirty(&SKind::Bar);
        }
        if shown <= crate::toast::FULL + 1 {
            self.st.notifs.more = false;
        }
        // the card whose reply field is open went away (time, closed from elsewhere): the field goes with it
        if self.st.notifs.replying.is_some_and(|id| !self.st.notifs.popups.contains(&id)) {
            self.st.notifs.replying = None;
            self.st.notifs.reply_focus = false;
            self.st.reply.field.wipe();
            self.notif_kb();
        }
        let empty = shown == 0 || self.st.locked;
        let ids = self.find(&SKind::Notifs);
        if empty {
            for id in ids {
                self.destroy(id);
            }
            self.st.notifs.hover = false;
            return;
        }
        let (w, h) = size(&self.st, &mut self.res.fonts);
        if ids.is_empty() {
            let out = self.focus_out();
            let (anchor, margin) = self.notif_place(&out, w);
            let excl = if crate::island::side(&self.st) { -1 } else { 0 };
            self.mk(SKind::Notifs, &out, Layer::Overlay, "neri-notif", anchor, (w, h), margin, excl, crate::reply::kb_mode(self.st.notifs.replying.is_some()));
        } else {
            for id in ids {
                if let Some(s) = self.surfs.get_mut(&id) {
                    if s.h != h || s.w != w {
                        s.layer.set_size(w as u32, h as u32);
                        s.layer.commit();
                    }
                    s.dirty = true;
                }
            }
        }
    }

    /// карточка-пример, когда место уведомлений меняют в настройках: видно, куда они встанут
    pub fn notif_preview(&mut self) {
        self.toast_note("уведомления — здесь", "так встанут новые карточки");
    }

    /// своя карточка в обход D-Bus: короткое сообщение от самого шелла
    /// puts a card aside for `secs`: it leaves the screen and the history, and a small card says when it comes back
    /// the pill under the pointer drops the card, a short time after the pointer is gone the card folds back (so it does not flicker)
    pub fn pill_tick(&mut self) {
        self.token_flush();
        let hov = crate::island::pill_hovered();
        let ns = &mut self.st.notifs;
        if ns.popups.is_empty() {
            ns.pill_hover = false;
            if ns.expanded {
                ns.expanded = false;
            }
            ns.away_since = None;
            return;
        }
        let was = ns.pill_hover;
        ns.pill_hover = hov;
        let on = self.st.set.notif_drop_on.as_str();
        let mut changed = was != hov;
        if hov && on == "hover" && !ns.expanded {
            ns.expanded = true;
            changed = true;
        }
        if ns.expanded {
            if hov || ns.hover {
                ns.away_since = None;
            } else {
                let at = *ns.away_since.get_or_insert_with(Instant::now);
                if at.elapsed() >= std::time::Duration::from_millis(PILL_GRACE_MS) {
                    ns.expanded = false;
                    ns.away_since = None;
                    changed = true;
                }
            }
        }
        if changed {
            self.sync_notifs();
        }
    }

    /// the pill was clicked (drop on click) or the key was pressed: the card drops or folds
    pub fn pill_expand_toggle(&mut self) {
        let ns = &mut self.st.notifs;
        ns.expanded = !ns.expanded;
        ns.away_since = None;
        self.sync_notifs();
    }

    pub fn notif_snooze(&mut self, id: u32, secs: u64) {
        if self.st.notifs.snooze(id, secs) {
            crate::dbus::notif_closed(id, 2);
            self.sync_notifs();
            let tm = neri_px::time::local_now();
            let until = snooze_until(tm.hour, tm.min, tm.sec, secs);
            self.toast_note(&crate::tf!("отложено до {}", "snoozed until {}", "adiado até {}", until), "");
        }
    }

    pub fn toast_note(&mut self, summary: &str, body: &str) {
        self.toast_note_plus(summary, body, None);
    }

    /// a copy that closes its window says it worked: a card "Copied" with the first part of the text (never silent)
    pub fn copied_note(&mut self, what: &str) {
        let one_line: String = what.chars().filter(|c| !c.is_control()).take(80).collect();
        self.toast_note(&crate::tf!("Скопировано", "Copied", "Copiado"), &one_line);
    }

    /// сказать человеку важное, что случилось ДО появления экранов (при запуске): через 3 секунды, когда карточке есть где встать
    pub fn notice_later(&mut self, summary: &str, body: &str) {
        self.st.notices.push((summary.to_string(), body.to_string(), Instant::now() + std::time::Duration::from_secs(3)));
    }

    /// раз в тик: что подошло по времени, выходит карточкой
    pub fn notices_tick(&mut self) {
        if self.st.notices.iter().any(|n| Instant::now() >= n.2) {
            let now = Instant::now();
            let (ready, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.st.notices).into_iter().partition(|n| now >= n.2);
            self.st.notices = wait;
            for (summary, body, _) in ready {
                self.toast_alert(&summary, &body);
            }
        }
    }

    /// сообщение, которое нельзя пропустить: критическое, «не беспокоить» его не прячет (экран не заперт, замок
    /// не встал — человек должен узнать сразу)
    pub fn toast_alert(&mut self, summary: &str, body: &str) {
        let id = 9_500_000 + 499_999;
        let n = crate::dbus::Incoming { id, app: "neri".into(), icon: String::new(), summary: crate::i18n::tr(summary).into(), body: crate::i18n::tr(body).into(), actions: vec![], urgency: 2, image: None, timeout: -1, progress: None, entry: String::new(), open: String::new() };
        self.on_notif(n);
    }

    /// то же, с репликой рыбки второй строкой (personality.rs)
    pub fn toast_note_plus(&mut self, summary: &str, body: &str, quip: Option<String>) {
        // свои номера по кругу 9 500 000…9 999 999: не совпадают друг с другом и с карточкой обновления (update.rs NOTE_ID)
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let id = 9_500_000 + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % 500_000;
        let n = crate::dbus::Incoming { id, app: "neri".into(), icon: String::new(), summary: crate::i18n::tr(summary).into(), body: match quip { Some(q) => format!("{}\n{q}", crate::i18n::tr(body)), None => crate::i18n::tr(body).into() }, actions: vec![], urgency: 1, image: None, timeout: -1, progress: None, entry: String::new(), open: String::new() };
        self.on_notif(n);
    }

    /// всё из истории и со стола; можно вернуть (Super+Z) ещё UNDO_S секунд
    pub fn notif_clear_all(&mut self) {
        for id in self.st.notifs.history.iter().map(|n| n.id).collect::<Vec<_>>() {
            crate::dbus::notif_closed(id, 2);
        }
        for k in self.st.notifs.history.iter().map(|n| group_key(&n.app)).collect::<std::collections::HashSet<_>>() {
            crate::listfx::vanish(crate::listfx::key_of(&k));
        }
        self.st.notifs.take_for_undo(|_| true);
        self.st.notifs.popups.clear();
        self.st.notifs.leaving.clear();
        self.sync_notifs();
        self.resize_popup();
        self.dirty(&SKind::Popup);
        self.dirty(&SKind::Bar);
        if let Some(q) = self.quip_for(crate::personality::Event::NotifsCleared) {
            self.toast_note("Neri", &q);
        }
    }

    /// клавиша: убрать самую свежую карточку на столе (в истории она остаётся)
    pub fn notif_key_dismiss(&mut self) {
        let Some(id) = self.st.notifs.popups.first().copied() else { return };
        self.st.notifs.remove(id, false);
        crate::dbus::notif_closed(id, 2);
        self.sync_notifs();
    }

    /// клавиша или `msg notif snooze [минут]`: самая свежая карточка на столе уходит и вернётся позже (по умолчанию через 10 минут)
    pub fn notif_key_snooze(&mut self, minutes: u64) {
        let Some(id) = self.st.notifs.popups.first().copied() else { return };
        if self.st.notifs.snooze(id, minutes.clamp(1, 24 * 60) * 60) {
            crate::dbus::notif_closed(id, 2);
            self.sync_notifs();
            self.toast_note(&crate::tf!("напомню через {} мин", "will remind you in {} min", "lembro em {} min", minutes), "");
        }
    }

    /// клавиша: действие по умолчанию самой свежей карточки на столе (как щелчок по ней)
    pub fn notif_key_open(&mut self) {
        if let Some(id) = self.st.notifs.popups.first().copied() {
            self.notif_click(id, true);
        }
    }

    /// the person invoked action `key` of notification `id`: the program gets an xdg-activation token first (so it may raise its own window),
    /// then ActionInvoked, then the card is closed. Returns true when all of that is left to the compositor's answer (the caller must not
    /// send NotificationClosed itself); without the protocol or a seat it sends ActionInvoked at once and returns false
    pub fn notif_invoke(&mut self, id: u32, key: &str, surface: Option<u32>) -> bool {
        let seat = self.seat.seats().next();
        let wl = surface.and_then(|s| self.surfs.get(&s)).map(|s| s.layer.wl_surface().clone());
        let (Some(act), Some(seat)) = (self.activation.as_ref(), seat) else {
            crate::dbus::notif_action(id, key);
            return false;
        };
        self.token_wait.push((id, key.to_string(), Instant::now()));
        let data = crate::wayland::NotifToken { base: smithay_client_toolkit::activation::RequestData { app_id: Some("neri-shell".into()), seat_and_serial: Some((seat, self.press_serial)), surface: wl }, id, key: key.to_string() };
        act.request_token_with_data::<App, crate::wayland::NotifToken>(&self.qh, data);
        true
    }

    /// a token that never came (a compositor that ignores the request) must not lose the click: after this long the action goes out without it
    pub fn token_flush(&mut self) {
        let stale: Vec<(u32, String)> = self.token_wait.iter().filter(|w| w.2.elapsed().as_millis() > TOKEN_WAIT_MS).map(|w| (w.0, w.1.clone())).collect();
        self.token_wait.retain(|w| w.2.elapsed().as_millis() <= TOKEN_WAIT_MS);
        for (id, key) in stale {
            crate::dbus::notif_action(id, &key);
            crate::dbus::notif_closed(id, 2);
        }
    }

    /// open what a card named: the picture in the viewer, a folder in the file manager, anything else by its default program
    fn open_note_target(t: OpenTarget) {
        match t {
            OpenTarget::Url(u) => App::spawn(&["xdg-open".into(), u]),
            OpenTarget::Image(p) if crate::proc::have("neri-view") => App::spawn(&["neri-view".into(), p.to_string_lossy().to_string()]),
            OpenTarget::Image(p) | OpenTarget::File(p) => App::spawn(&["xdg-open".into(), p.to_string_lossy().to_string()]),
            OpenTarget::Dir(p) => App::open_dir(p.to_string_lossy().to_string()),
        }
    }

    pub fn notif_click(&mut self, id: u32, default: bool) {
        let mut deferred = false;
        if default {
            let target = self.st.notifs.get(id).map(|n| (n.actions.iter().any(|a| a.0 == "default"), n.app.clone(), n.entry.clone(), n.summary.clone(), n.body.clone(), n.open.clone()));
            if let Some((has_default, app, entry, summary, body, open)) = target {
                let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
                // take the person to the app: its window (and with it its workspace and monitor), or the app itself when it has none open
                match pick_window(&self.st.niri.wins, &app, &entry, &summary, &body) {
                    Some(win) => self.st.niri.act(serde_json::json!({"FocusWindow": {"id": win}})),
                    // the sender named what the card is about (a saved picture, a recording, a page): open that, not the sender again
                    None if open_target(&open, &home).is_some() => {
                        if let Some(t) = open_target(&open, &home) {
                            Self::open_note_target(t);
                        }
                    }
                    None => {
                        let id = if entry.is_empty() { app.to_lowercase() } else { entry.trim_end_matches(".desktop").to_string() };
                        if let Some(tab) = settings_tab_for(&id) {
                            // a system message with no window of its own: the Settings page that deals with it
                            self.open_settings_tab(tab);
                        } else if self.st.apps.iter().any(|a| a.id.trim_end_matches(".desktop").eq_ignore_ascii_case(&id)) {
                            self.launch_by_id(&id, None);
                        }
                    }
                }
                // the app's own default action (a browser raises the right tab)
                if has_default {
                    deferred = self.notif_invoke(id, "default", self.kb_surf.or(self.ptr.map(|p| p.0)));
                }
            }
        }
        self.st.notifs.remove(id, false);
        if !deferred {
            crate::dbus::notif_closed(id, 2);
        }
        self.sync_notifs();
    }
}

/// what a click on a card may open (the `x-neri-open` hint)
#[derive(Debug, PartialEq)]
pub enum OpenTarget {
    Url(String),
    Image(std::path::PathBuf),
    File(std::path::PathBuf),
    Dir(std::path::PathBuf),
}

/// the hint is only believed when it is a web address or mail link, or a file or folder inside the person's own home that is not a program,
/// not a launcher entry and not in a hidden folder (`~/.config`, `~/.local`): a program that sends cards must not start things by them
pub fn open_target(hint: &str, home: &std::path::Path) -> Option<OpenTarget> {
    let t = hint.trim();
    if t.is_empty() || t.chars().any(|c| c.is_control()) {
        return None;
    }
    let low = t.to_lowercase();
    if low.starts_with("https://") || low.starts_with("http://") || low.starts_with("mailto:") {
        return Some(OpenTarget::Url(t.to_string()));
    }
    let raw = t.strip_prefix("file://").unwrap_or(t);
    if !raw.starts_with('/') || home.as_os_str().is_empty() {
        return None;
    }
    let p = std::fs::canonicalize(raw).ok()?;
    let home = std::fs::canonicalize(home).ok()?;
    let rel = p.strip_prefix(&home).ok()?;
    if rel.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')) {
        return None;
    }
    let md = std::fs::metadata(&p).ok()?;
    if md.is_dir() {
        return Some(OpenTarget::Dir(p));
    }
    use std::os::unix::fs::PermissionsExt;
    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    const PROGRAMS: &[&str] = &["desktop", "sh", "bash", "zsh", "fish", "py", "pl", "rb", "js", "appimage", "run", "bin", "exe", "jar", "so", "service", "timer", "socket", "path", "mount", "automount", "swap", "target", "scope", "slice", "rs", "lua", "php", "bat", "cmd", "command", "ps1", "vbs", "lnk", "dll", "msi", "deb", "rpm", "flatpakref", "flatpakrepo", "pkla"];
    if !md.is_file() || md.permissions().mode() & 0o111 != 0 || PROGRAMS.contains(&ext.as_str()) {
        return None;
    }
    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
        Some(OpenTarget::Image(p))
    } else {
        Some(OpenTarget::File(p))
    }
}

/// the Settings page for a message from a part of the system that has no window of its own
pub fn settings_tab_for(app: &str) -> Option<&'static str> {
    let a = app.trim().trim_end_matches(".desktop").to_lowercase();
    Some(match a.as_str() {
        "neri-update" | "neri-updates" | "packagekit" | "gnome-software" | "org.gnome.software" | "fwupd" | "org.freedesktop.packagekit" => "updates",
        "networkmanager" | "nm-applet" | "network" | "nm-connection-editor" => "network",
        "bluetooth" | "bluez" | "blueman" | "blueman-applet" => "bt",
        "power" | "upower" | "battery" | "power-profiles-daemon" => "power",
        _ => return None,
    })
}

/// the window a clicked notification belongs to: the windows of the sending application (by desktop entry, then by the application name) and,
/// when there are several (a browser), the one whose title names the site the message came from (a word of the title or text of the
/// message), else the most recently focused one
pub fn pick_window(wins: &[crate::niri::Win], app: &str, entry: &str, summary: &str, body: &str) -> Option<u64> {
    let norm = |s: &str| s.trim().trim_end_matches(".desktop").to_lowercase();
    let (app, entry) = (norm(app), norm(entry));
    let last = |s: &str| s.rsplit('.').next().unwrap_or(s).to_string();
    let same = |id: &str| {
        let id = norm(id);
        !id.is_empty() && ((!entry.is_empty() && (id == entry || last(&id) == last(&entry))) || (!app.is_empty() && (id == app || last(&id) == app || app.contains(&last(&id)) && last(&id).len() >= 3)))
    };
    let cands: Vec<&crate::niri::Win> = wins.iter().filter(|w| same(&w.app_id)).collect();
    let words: Vec<String> = format!("{summary} {body}").to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4 && *w != app && !["http", "https", "www", "com"].contains(w)).map(str::to_string).collect();
    cands
        .into_iter()
        .max_by(|a, b| {
            let score = |w: &crate::niri::Win| {
                let t = w.title.to_lowercase();
                words.iter().filter(|k| t.contains(k.as_str())).count()
            };
            score(a).cmp(&score(b)).then(a.ts.total_cmp(&b.ts))
        })
        .map(|w| w.id)
}

/// места карточек уведомлений (notifPos) и OSD (osdPos) по кругу в настройках: значение, подпись
pub const POS: &[(&str, &str)] =
    &[("top-right", "справа сверху"), ("top-left", "слева сверху"), ("top", "сверху по центру"), ("bottom-right", "справа снизу"), ("bottom-left", "слева снизу"), ("bottom", "снизу по центру")];
pub const OSD_POS: &[(&str, &str)] = &[
    ("bottom", "снизу"),
    ("top", "сверху"),
    ("center", "по центру"),
    ("top-left", "слева сверху"),
    ("top-right", "справа сверху"),
    ("left", "слева"),
    ("right", "справа"),
    ("bottom-left", "слева снизу"),
    ("bottom-right", "справа снизу"),
];

/// when a pill's fade starts: a pill that is already showing the same thing keeps its start (a held key must not restart the fade at every step)
pub fn osd_start(shown: Option<(&'static str, Instant)>, kind: &str, now: Instant) -> Instant {
    match shown {
        Some((k, at)) if k == kind => at,
        _ => now,
    }
}

impl App {
    /// OSD громкости, яркости, раскладки, таймера снимка (osdPos)
    pub fn show_osd(&mut self, kind: &'static str) {
        if self.st.locked {
            return;
        }
        let fresh = self.st.osd.is_none();
        // the pill's fade starts once: a key held down changes the value many times, and every change used to restart the fade (a dim flash
        // at each step); the hold timer is separate
        let start = osd_start(self.st.osd, kind, Instant::now());
        self.st.osd = Some((kind, start));
        self.st.osd_last = Instant::now();
        // остров: громкость и яркость — таблетка в баре, отдельной поверхности нет
        if crate::island::on(&self.st) && (kind == "media" || self.st.set.island_osd) {
            self.dirty(&SKind::Bar);
            return;
        }
        if fresh || self.find(&SKind::Osd).is_empty() {
            let out = self.focus_out();
            // osdPos: у края или в углу, отступ — от бара, если он с той стороны; по центру экрана — без отступа.
            // Исключённые зоны OSD не видит (-1): место бара прибавляем сами
            let (bt, br, bb, bl) = self.bar_reserve(&out);
            let o = self.st.set.num("osd_offset");
            let p = self.st.set.osd_pos.clone();
            let mut anchor = Anchor::empty();
            let (mut mt, mut mr, mut mb, mut ml) = (0, 0, 0, 0);
            let side_osd = crate::island::side(&self.st) && (kind == "media" || self.st.set.island_osd);
            let side_rect = if side_osd { self.bar_rect(&out) } else { None };
            let mut size = (308, 64 + 8);
            if let Some(brect) = side_rect {
                // beside a vertical rail: the capsule on the middle of the rail, flush on its inner edge
                size = crate::osd::side_size(&self.st);
                let (ow, oh) = self.output_size(&out);
                let left = self.st.set.bar_pos == "left";
                let (top, inset) = crate::island::side_place(brect, left, (ow, oh), size, true);
                anchor = Anchor::TOP | if left { Anchor::LEFT } else { Anchor::RIGHT };
                (mt, mr, ml) = (top, if left { 0 } else { inset }, if left { inset } else { 0 });
            } else if p.starts_with("top") {
                anchor |= Anchor::TOP;
                mt = bt + o;
            } else if p.starts_with("bottom") {
                anchor |= Anchor::BOTTOM;
                mb = bb + o;
            }
            if side_rect.is_none() {
                if p.ends_with("left") {
                    anchor |= Anchor::LEFT;
                    ml = bl + 12;
                } else if p.ends_with("right") {
                    anchor |= Anchor::RIGHT;
                    mr = br + 12;
                }
            }
            let margin = (mt, mr, mb, ml);
            let id = self.mk(SKind::Osd, &out, Layer::Overlay, "neri-osd", anchor, size, margin, -1, KeyboardInteractivity::None);
            if let Some(s) = self.surfs.get(&id) {
                if let Ok(r) = smithay_client_toolkit::compositor::Region::new(&self.compositor) {
                    s.layer.wl_surface().set_input_region(Some(r.wl_region()));
                }
            }
        }
        self.dirty(&SKind::Osd);
    }
}

#[cfg(test)]
mod pill_tests {
    use super::{chamfer_spans, round_spans};

    #[test]
    fn a_pill_is_round_at_the_ends_and_straight_between() {
        let s = round_spans(56, 28, 28);
        assert_eq!(s.len(), 56);
        assert!(s[0].0 > 10, "the top row is far in: {:?}", s[0]);
        assert!(s[27].0 <= 1 && s[28].0 <= 1, "the middle rows reach the edge");
        // симметрия сверху вниз и слева направо
        for i in 0..28 {
            assert_eq!(s[i], s[55 - i], "row {i}");
            assert_eq!(s[i].0, s[i].1);
        }
        // ступени идут к краю не вспять
        assert!(s[..28].windows(2).all(|w| w[0].0 >= w[1].0));
    }

    #[test]
    fn a_short_card_never_gets_a_radius_bigger_than_half_its_height() {
        let s = round_spans(20, 18, 18);
        assert!(s[0].0 <= 10 && s.len() == 20);
        assert_eq!(round_spans(10, 0, 0).iter().filter(|x| x.0 > 0).count(), 0, "no radius: a plain box");
    }
}

#[cfg(test)]
mod dup_tests {
    fn win(id: u64, app_id: &str, title: &str, ts: f64) -> crate::niri::Win {
        crate::niri::Win { id, title: title.into(), app_id: app_id.into(), ts, ..Default::default() }
    }

    #[test]
    fn a_clicked_notification_finds_the_window_of_its_app() {
        let wins = vec![win(1, "firefox", "Inbox - Gmail - Mozilla Firefox", 5.0), win(2, "firefox", "(3) WhatsApp - Mozilla Firefox", 3.0), win(3, "kitty", "~", 9.0), win(4, "org.chromium.Chromium", "Docs", 1.0)];
        // (app name, desktop entry, summary, body, window)
        let table: [(&str, &str, &str, &str, Option<u64>); 8] = [
            ("Firefox", "", "Anna", "web.whatsapp.com", Some(2)),
            ("Firefox", "firefox", "New mail", "mail.google.com Gmail", Some(1)),
            ("Firefox", "firefox.desktop", "Something", "no site named", Some(1)),
            ("kitty", "", "done", "", Some(3)),
            ("Chromium", "org.chromium.Chromium", "Docs", "", Some(4)),
            ("Telegram", "org.telegram.desktop", "Bob", "hi", None),
            ("", "", "x", "y", None),
            ("Mail", "", "hi", "", None),
        ];
        for (app, entry, s, b, want) in table {
            assert_eq!(pick_window(&wins, app, entry, s, b), want, "{app} / {entry} / {s}");
        }
        assert_eq!(pick_window(&[], "Firefox", "firefox", "a", "b"), None, "no windows at all");
    }

    use super::*;

    #[test]
    fn three_identical_notifications_become_one_card_marked_x3() {
        let mut ns = Notifs::default();
        for id in 1..=3 {
            ns.add(note(id, "mail", "New mail", "From Sam"), 50, true, 5);
        }
        assert_eq!(ns.history.len(), 1, "one entry, not three");
        assert_eq!((ns.history[0].id, ns.history[0].count), (3, 3), "the newest id, counted three times");
        assert_eq!(ns.popups, vec![3], "one popup");
    }

    #[test]
    fn different_messages_stay_separate_and_keep_their_own_counts() {
        let mut ns = Notifs::default();
        ns.add(note(1, "mail", "New mail", "From Sam"), 50, true, 5);
        ns.add(note(2, "mail", "New mail", "From Alex"), 50, true, 5);
        ns.add(note(3, "mail", "New mail", "From Sam"), 50, true, 5);
        assert_eq!(ns.history.len(), 2);
        assert_eq!(ns.get(3).map(|n| n.count), Some(2));
        assert_eq!(ns.get(2).map(|n| n.count), Some(1));
        assert_eq!(ns.popups, vec![3, 2]);
    }

    #[test]
    fn a_muted_or_quiet_repeat_is_counted_in_history_without_popping_up() {
        let mut ns = Notifs::default();
        ns.add(note(1, "steam", "Download complete", ""), 50, false, 5);
        ns.add(note(2, "steam", "Download complete", ""), 50, false, 5);
        assert_eq!(ns.history.len(), 1);
        assert_eq!(ns.history[0].count, 2);
        assert!(ns.popups.is_empty());
    }

    #[test]
    fn replacing_by_the_same_id_updates_in_place_and_is_not_a_repeat() {
        let mut ns = Notifs::default();
        ns.add(note(1, "player", "Track 1", ""), 50, true, 5);
        ns.add(note(1, "player", "Track 2", ""), 50, true, 5);
        assert_eq!(ns.history.len(), 1);
        assert_eq!((ns.history[0].summary.as_str(), ns.history[0].count), ("Track 2", 1));
    }

    #[test]
    fn the_history_is_capped_and_only_the_newest_popups_stay() {
        let mut ns = Notifs::default();
        for id in 1..=12 {
            ns.add(note(id, "app", &format!("message {id}"), ""), 10, true, 3);
        }
        assert_eq!(ns.history.len(), 10);
        assert_eq!(ns.popups, vec![12, 11, 10]);
    }

    fn note(id: u32, app: &str, summary: &str, body: &str) -> Note {
        Note { id, app: app.into(), icon: String::new(), summary: summary.into(), body: body.into(), actions: vec![], critical: false, image: None, born: Instant::now(), time: "12:00".into(), life: 7.0, left: 7.0, count: 1, progress: None, entry: String::new(), open: String::new() }
    }

    #[test]
    fn the_same_message_from_the_same_app_is_a_repeat() {
        let a = note(1, "mail", "New mail", "From Sam");
        assert!(same_message(&a, &note(2, "mail", "New mail", "From Sam")));
        assert!(!same_message(&a, &note(2, "mail", "New mail", "From Alex")), "a different text is a different message");
        assert!(!same_message(&a, &note(2, "chat", "New mail", "From Sam")), "a different app too");
        assert!(!same_message(&a, &note(1, "mail", "New mail", "From Sam")), "an update of the same id is not a repeat");
    }

    #[test]
    fn an_old_message_is_not_a_repeat() {
        let mut a = note(1, "mail", "New mail", "");
        a.born = Instant::now() - std::time::Duration::from_secs(300);
        assert!(!same_message(&a, &note(2, "mail", "New mail", "")), "after two minutes it is news again");
    }
}

#[cfg(test)]
mod mute_tests {
    use super::{chamfer_spans, is_muted};

    #[test]
    fn muting_matches_the_app_by_name_ignoring_case_and_spaces() {
        assert!(is_muted("steam, Discord ,mail", "discord"));
        assert!(is_muted("steam", "STEAM"));
        assert!(!is_muted("steam", "steam-runtime"), "whole names only");
        assert!(!is_muted("", "steam"));
        assert!(!is_muted(", ,", ""));
        assert!(!is_muted("steam", ""), "an app with no name is never muted");
    }

    #[test]
    fn a_chamfer_steps_one_pixel_per_row_on_both_ends_and_a_plain_box_has_none() {
        let s = chamfer_spans(20, 5, 5);
        assert_eq!(&s[..6], &[(5, 5), (4, 4), (3, 3), (2, 2), (1, 1), (0, 0)]);
        assert_eq!(&s[14..], &[(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5)]);
        assert!(chamfer_spans(10, 0, 0).iter().all(|x| *x == (0, 0)));
        // сторона у бара плоская: сверху фаски нет
        assert!(chamfer_spans(30, 0, 5)[..20].iter().all(|x| *x == (0, 0)));
    }
}

#[cfg(test)]
mod group_tests {
    use super::*;

    fn note(id: u32, app: &str) -> Note {
        Note { id, app: app.into(), icon: String::new(), summary: format!("s{id}"), body: String::new(), actions: vec![], critical: false, image: None, born: Instant::now(), time: String::new(), life: 5.0, left: 5.0, count: 1, progress: None, entry: String::new(), open: String::new() }
    }

    #[test]
    fn the_history_search_wants_every_word_in_any_part() {
        let mut n = note(1, "Telegram");
        n.summary = "Ann: are we on for tonight?".into();
        n.body = "see you at eight".into();
        assert!(matches_query(&n, "ann tonight"), "words from different places");
        assert!(matches_query(&n, "TELEGRAM eight"), "case does not matter");
        assert!(!matches_query(&n, "ann tomorrow"), "one missing word fails");
        assert!(matches_query(&n, ""), "an empty query shows everything");
    }

    #[test]
    fn what_was_cleared_comes_back_once_and_clears_together_if_quick() {
        let mut ns = Notifs::default();
        for i in 1..=4 {
            ns.history.push(note(i, "app"));
        }
        assert_eq!(ns.take_for_undo(|n| n.id == 2), 1);
        assert_eq!(ns.take_for_undo(|n| n.id == 3), 1, "a second × right after joins the first");
        assert_eq!(ns.history.len(), 2);
        assert_eq!(ns.restore(50), 2, "both come back with one undo");
        assert_eq!(ns.history.len(), 4);
        assert_eq!(ns.restore(50), 0, "nothing left to undo");
    }

    #[test]
    fn history_groups_by_app_in_order_of_the_newest_member() {
        let h = vec![note(5, "Mail"), note(4, "chat"), note(3, "mail"), note(2, ""), note(1, "Chat")];
        let g = groups(&h);
        assert_eq!(g.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), vec!["mail", "chat", "система"]);
        assert_eq!(g[0].1, vec![0, 2], "mail: the newest first, case ignored");
        assert_eq!(g[1].1, vec![1, 4]);
        assert_eq!(g[2].1, vec![3], "a note with no app goes to the system group");
        assert!(groups(&[]).is_empty());
    }
}

#[cfg(test)]
mod action_tests {
    #[test]
    fn action_buttons_pack_into_rows_that_fit() {
        use super::pack_actions;
        assert!(pack_actions(&[], 300, 6).is_empty());
        assert_eq!(pack_actions(&[80], 300, 6), vec![vec![0]]);
        assert_eq!(pack_actions(&[80, 80, 80], 300, 6), vec![vec![0, 1, 2]]);
        // 4 × 90 + 3 gaps = 378 > 300: two rows
        assert_eq!(pack_actions(&[90, 90, 90, 90], 300, 6), vec![vec![0, 1, 2], vec![3]]);
        // exactly on the edge stays in one row, one pixel over wraps
        assert_eq!(pack_actions(&[147, 147], 300, 6), vec![vec![0, 1]]);
        assert_eq!(pack_actions(&[148, 147], 300, 6), vec![vec![0], vec![1]]);
        // a button wider than the card is alone and counts as the card width, the next starts a new row
        assert_eq!(pack_actions(&[500, 40], 300, 6), vec![vec![0], vec![1]]);
        // never an empty row, every button once
        let rows = pack_actions(&[60, 70, 300, 50, 50, 50, 50, 50], 300, 6);
        assert!(rows.iter().all(|r| !r.is_empty()));
        assert_eq!(rows.iter().flatten().count(), 8);
    }
}

#[cfg(test)]
mod snooze_tests {
    use super::*;

    fn note(id: u32) -> Note {
        Note { id, app: "mail".into(), icon: String::new(), summary: format!("s{id}"), body: String::new(), actions: vec![], critical: false, image: None, born: Instant::now(), time: String::new(), life: 5.0, left: 5.0, count: 1, progress: None, entry: String::new(), open: String::new() }
    }

    #[test]
    fn the_copy_button_takes_title_and_text() {
        let mut n = note(1);
        n.body = String::new();
        n.summary = "Title".into();
        assert_eq!(copy_text(&n), "Title");
        n.body = "Body".into();
        assert_eq!(copy_text(&n), "Title\nBody");
    }

    #[test]
    fn a_held_volume_key_never_restarts_the_fade() {
        let t0 = Instant::now();
        let later = t0 + std::time::Duration::from_millis(300);
        assert_eq!(osd_start(Some(("volume", t0)), "volume", later), t0, "same pill: the fade stays where it was (no dim frame per step)");
        assert_eq!(osd_start(Some(("volume", t0)), "bright", later), later, "another pill fades in on its own");
        assert_eq!(osd_start(None, "volume", later), later);
    }

    #[test]
    fn the_card_drops_by_the_rules_of_the_style() {
        // style, rich, critical, always, expanded, quiet
        assert!(!card_shows("pill", true, false, false, false, false), "a pill first, even for a long message");
        assert!(card_shows("pill", false, false, false, true, false), "hover or click drops it");
        assert!(card_shows("pill", false, true, false, false, false), "an urgent one drops at once");
        assert!(card_shows("pill", false, false, true, false, false), "so does an app marked always drop");
        assert!(!card_shows("pill", false, true, false, false, true), "but not while typing, full screen or in a game");
        assert!(card_shows("pill", false, false, false, true, true), "your own hover still works then");
        assert!(card_shows("card", true, false, false, false, false) && !card_shows("card", false, false, false, true, false), "card: the old way");
        assert!(card_shows("both", false, false, false, true, false) && card_shows("both", true, false, false, false, false));
    }

    #[test]
    fn a_card_without_an_icon_gets_the_glyph_of_its_kind() {
        let mut n = note(1);
        n.app = "Files".into();
        assert_eq!(kind_icon(&n), "bell");
        n.app = "Thunderbird".into();
        assert_eq!(kind_icon(&n), "mail");
        n.app = "Steam".into();
        assert_eq!(kind_icon(&n), "download");
        n.app = "Telegram".into();
        assert_eq!(kind_icon(&n), "chat");
        n.critical = true;
        assert_eq!(kind_icon(&n), "warning");
    }

    #[test]
    fn a_snooze_says_when_the_card_comes_back() {
        assert_eq!(snooze_until(18, 35, 0, 600), "18:45");
        assert_eq!(snooze_until(23, 50, 30, 3600), "00:50");
        assert_eq!(snooze_until(10, 0, 0, snooze_secs(0x112, 10, 0, 0)), "09:00");
    }

    #[test]
    fn the_snooze_button_picks_the_time() {
        assert_eq!(snooze_secs(0x110, 12, 0, 0), 600, "left: ten minutes");
        assert_eq!(snooze_secs(0x111, 12, 0, 0), 3600, "right: an hour");
        // middle: 9:00 tomorrow; at 22:30 that is 10 h 30 min away
        assert_eq!(snooze_secs(0x112, 22, 30, 0), 10 * 3600 + 30 * 60);
        assert_eq!(snooze_secs(0x112, 0, 0, 0), 33 * 3600);
    }

    #[test]
    fn a_snoozed_card_leaves_the_screen_and_the_history_and_comes_back_when_its_time_is_up() {
        let mut ns = Notifs::default();
        ns.add(note(1), 50, true, 5);
        ns.add(note(2), 50, true, 5);
        assert!(ns.snooze(2, 600));
        assert!(ns.popups == vec![1] && ns.history.len() == 1, "gone from the screen and from the history");
        assert!(ns.wake_due(Instant::now()).is_empty(), "not yet");
        let later = Instant::now() + std::time::Duration::from_secs(601);
        let back = ns.wake_due(later);
        assert_eq!(back.iter().map(|n| n.id).collect::<Vec<_>>(), vec![2]);
        assert!(ns.wake_due(later).is_empty(), "returned once");
        assert!(!ns.snooze(99, 60), "a card that does not exist cannot be snoozed");
    }

    #[test]
    fn snoozing_twice_keeps_one_entry() {
        let mut ns = Notifs::default();
        ns.add(note(1), 50, true, 5);
        assert!(ns.snooze(1, 60));
        ns.add(note(1), 50, true, 5);
        assert!(ns.snooze(1, 120));
        assert_eq!(ns.snoozed.len(), 1);
    }

    #[test]
    fn a_card_may_only_open_web_addresses_and_the_persons_own_plain_files() {
        use std::os::unix::fs::PermissionsExt;
        let home = std::env::temp_dir().join(format!("neri-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home); // ignore-ok: a scratch folder of the test
        std::fs::create_dir_all(home.join("Pictures")).unwrap();
        std::fs::create_dir_all(home.join(".config")).unwrap();
        let w = |rel: &str, mode: u32| {
            let p = home.join(rel);
            std::fs::write(&p, b"x").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
            p.to_string_lossy().to_string()
        };
        let (png, mp4, sh, exe, desk, hid) = (w("Pictures/a.png", 0o644), w("Pictures/b.mp4", 0o644), w("Pictures/run.sh", 0o644), w("Pictures/tool", 0o755), w("Pictures/x.desktop", 0o644), w(".config/c.png", 0o644));
        let h = home.as_path();
        assert!(matches!(open_target(&png, h), Some(OpenTarget::Image(_))));
        assert!(matches!(open_target(&format!("file://{png}"), h), Some(OpenTarget::Image(_))));
        assert!(matches!(open_target(&mp4, h), Some(OpenTarget::File(_))));
        assert!(matches!(open_target(&home.join("Pictures").to_string_lossy(), h), Some(OpenTarget::Dir(_))));
        for bad in [&sh, &exe, &desk, &hid, "/etc/passwd", "/usr/bin/env", "relative.png", "", "ftp://x/y", "javascript:alert(1)", "file:///etc/hostname"] {
            assert_eq!(open_target(bad, h), None, "{bad} must not open");
        }
        assert_eq!(open_target("https://web.whatsapp.com/", h), Some(OpenTarget::Url("https://web.whatsapp.com/".into())));
        assert_eq!(open_target("https://a\nb", h), None, "a control character is refused");
        // a link out of the home folder through a symbolic link is followed and refused
        std::os::unix::fs::symlink("/etc/hostname", home.join("Pictures/link.txt")).unwrap();
        assert_eq!(open_target(&home.join("Pictures/link.txt").to_string_lossy(), h), None);
        let _ = std::fs::remove_dir_all(&home); // ignore-ok: a scratch folder of the test
        assert_eq!(settings_tab_for("neri-update"), Some("updates"));
        assert_eq!(settings_tab_for("NetworkManager"), Some("network"));
        assert_eq!(settings_tab_for("firefox"), None);
    }
}

