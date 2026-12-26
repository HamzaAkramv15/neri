// Всплывашки бара (ЛКМ по модулю): календарь + история уведомлений, звук (выход, микрофон,
// громкость программ), музыка (обложка, кнопки, перемотка, эквалайзер), сеть (график ↓↑, Wi-Fi),
// bluetooth, система, трей (trayMode = arrow: значки программ списком).
// Клик мимо — закрыть (ловец кликов в app.rs), Esc — тоже.

use crate::app::{App, SKind, State};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use crate::widgets;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

/// виды всплывашек: `popup KIND`, `neri open KIND`, shot
pub const KINDS: &[&str] = &["cal", "sound", "media", "net", "bt", "sys", "profile", "tray", "weather", "privacy", "control"];

impl State {
    /// открыта всплывашка этого вида
    pub fn popup_is(&self, kind: &str) -> bool {
        self.popup.as_ref().is_some_and(|p| p.kind == kind)
    }
}

/// открытая всплывашка рисует плеер (время, полоса позиции)
pub fn shows_player(st: &State) -> bool {
    st.popup_is("media") || (st.popup_is("sound") && sound_media(st))
}

/// открытая всплывашка рисует эквалайзер (ему нужен захват звука)
pub fn shows_viz(st: &State) -> bool {
    st.set.media_viz != "off" && ((st.popup_is("media") && media_view(st) == "cover") || (st.popup_is("sound") && sound_media(st)))
}

/// вид всплывашки музыки (#13); текста у трека нет — обложка
pub fn media_view(st: &State) -> &str {
    let v = st.set.media_view.as_str();
    match v {
        "lyrics" | "both" if lyrics_none(st) => "cover",
        "lyrics" | "both" | "minimal" => v,
        _ => "cover",
    }
}

/// текст хотели показать, искали и не нашли
fn lyrics_none(st: &State) -> bool {
    matches!(st.set.media_view.as_str(), "lyrics" | "both") && st.lyrics.done && st.lyrics.lines.is_empty() && !st.media.title.is_empty()
}

/// высота строк текста песни: в виде «текст» и в виде «обложка и текст»
const LYR_TALL: i32 = 232;
const LYR_SHORT: i32 = 160;

/// the row heights of the Orbit dropdowns (36 high: the row floor of the type scale, 2 px between)
const WIFI_STEP: i32 = neri_px::tokens::size::ROW_H + 2;
const BT_STEP: i32 = neri_px::tokens::size::ROW_H + 4;
const TRAY_STEP: i32 = neri_px::tokens::size::ROW_H + 4;

pub fn size(kind: &str, st: &State) -> (i32, i32) {
    match kind {
        "cal" => (660, 372),
        "notifs" => (370, 372),
        "sound" => {
            let apps = st.audio.streams.len().min(6) as i32;
            let step = if crate::popkit::on(st) { neri_px::tokens::size::CHOICE_H + 2 } else { 26 };
            let list = |n: usize| if n > 1 { n.min(5) as i32 * step + 32 } else { 0 };
            let media = if sound_media(st) { 170 } else { 0 };
            let ports = sink_ports(st).map_or(0, |s| list(s.ports.len()));
            (420, 44 + 56 + list(st.audio.sinks.len()) + ports + 60 + list(st.audio.sources.len()) + if apps > 0 { 30 + apps * 46 } else { 0 } + media + 50)
        }
        "media" => {
            let time = if st.media.length > 0.0 { 24 } else { 0 };
            let card = match media_view(st) {
                "cover" if st.set.media_viz != "off" => 156,
                _ => 70,
            };
            let rest = match media_view(st) {
                "lyrics" => LYR_TALL,
                "both" => LYR_SHORT,
                _ if lyrics_none(st) => 22,
                _ => 0,
            };
            (420, 44 + 36 + card + time + rest + 4)
        }
        "net" if crate::popkit::on(st) && st.pop_orbits && st.net.wifi_present && st.net.wifi_on => {
            let msg = if st.net.msg.is_empty() { 0 } else { 24 };
            (440, 44 + 24 + st.net.active.len().max(1) as i32 * 22 + 6 + 40 + msg + ORBIT_H + 50)
        }
        "net" => {
            let msg = if st.net.msg.is_empty() { 0 } else { 24 };
            let wifi = if st.net.wifi_present { 40 + msg + if st.net.wifi_on { st.net.nets.len().min(8) as i32 * if crate::popkit::on(st) { WIFI_STEP } else { 28 } + if st.wifi_target.is_empty() { 0 } else { 44 } } else { 0 } } else { 0 };
            (420, 44 + 24 + st.net.active.len().max(1) as i32 * 22 + 130 + wifi + 50)
        }
        "privacy" => (380, crate::privacy::popup_h(st)),
        "control" => crate::control::size(st),
        "bt" if crate::popkit::on(st) && st.pop_orbits && st.bt.present && st.bt.powered => (440, 44 + 40 + if st.bt.msg.is_empty() { 0 } else { 24 } + ORBIT_H + 50),
        "bt" => (380, 44 + 40 + if st.bt.msg.is_empty() { 0 } else { 24 } + if st.bt.powered { st.bt.devices.len().clamp(1, 8) as i32 * if crate::popkit::on(st) { BT_STEP } else { 34 } } else { 30 } + 50),
        "sys" => (440, 44 + 4 * 74 + 40 + 50),
        "start" => crate::desk::start::size(st),
        "tray" => (300, 66 + tray_items(st).count().clamp(1, 12) as i32 * if crate::popkit::on(st) { TRAY_STEP } else { 32 }),
        // погода: шапка, сейчас, пять дней, строка о свежести; без города — подсказка
        "weather" => match crate::weather::ready(st) {
            Some(w) => (360, 44 + 36 + 70 + if w.days.is_empty() { 0 } else { 76 } + 4),
            // без города: значок, строка и кнопка «выбрать город»; ошибка запроса — две строки, как раньше
            None if crate::weather::key(&st.set).is_empty() => (340, 44 + 36 + 110),
            None => (340, 44 + 36 + 40),
        },
        "profile" => (340, 44 + if st.sys.bat.is_some() { 40 } else { 0 } + if st.prof.present { 36 * 3 + if st.prof.degraded.is_empty() { 0 } else { 26 } } else { 60 } + 30),
        _ => (300, 200),
    }
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    crate::bar::as_panel(ui, st, |ui| draw_popup(ui, st, w, h));
}

fn draw_popup(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some(p) = &st.popup else { return };
    let fr = R::new(0, 0, w - 6, h - 6);
    let orbit = crate::popkit::on(st);
    // как у бара (стиль, прозрачность, цвета, шрифт), если у бара есть своё; иначе — обычная рамка темы
    if crate::bar::follow_plate(ui, st, fr) {
        ui.zone(fr, Act::Block, Cur::Default);
    } else if orbit {
        crate::popkit::plate(ui, st, fr, matches!(p.kind, "bt" | "net" | "sound"));
        ui.zone(fr, Act::Block, Cur::Default);
    } else {
        ui.frame(fr, true);
    }
    // «язычок» к модулю бара
    let t = ui.t;
    if !orbit {
        ui.cv.fill(R::new(2, 0, fr.w - 4, 2), t.red);
    }
    let body = R::new(16, 12, fr.w - 32, fr.h - 24);
    match p.kind {
        "cal" => cal(ui, st, body),
        "notifs" => notif_centre(ui, st, body),
        "sound" => sound(ui, st, body),
        "media" => media(ui, st, body),
        "net" => net(ui, st, body),
        "bt" => bt(ui, st, body),
        "privacy" => crate::privacy::popup(ui, st, body),
        "control" => crate::control::draw(ui, st, body),
        "sys" => sys(ui, st, body),
        "profile" => profile(ui, st, body),
        "tray" => tray(ui, st, body),
        "start" => crate::desk::start::draw(ui, st, body),
        "weather" => weather(ui, st, body),
        _ => {}
    }
}

pub(crate) fn head(ui: &mut Ui, st: &State, r: R, icon: &str, title: &str, sub: &str) -> i32 {
    if crate::popkit::on(st) {
        return crate::popkit::head(ui, st, r, icon, title, sub);
    }
    let t = ui.t;
    ui.cv.icon(icon, r.x, r.y + 3, 2, t.red);
    let w = ui.text_in(PX, R::new(r.x + 22, r.y, r.w - 22, 20), title, t.text);
    if !sub.is_empty() {
        ui.text_in(PX, R::new(r.x + 30 + w, r.y, r.w - 40 - w, 20), sub, t.text_faint);
    }
    ui.cv.fill(R::new(r.x, r.y + 26, r.w, 1), t.border);
    r.y + 36
}

// ── погода (#6) ─────────────────────────────────────────────────────────────
fn weather(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let mut y = head(ui, st, b, "cloud", "погода", "");
    let Some(w) = crate::weather::ready(st) else {
        if crate::weather::key(&st.set).is_empty() {
            // города ещё нет: не путь по настройкам, а кнопка, которая открывает нужную страницу
            ui.cv.icon("cloud", b.x + b.w / 2 - 14, y + 12, 4, t.text_faint);
            ui.text_center(PX, R::new(b.x, y + 52, b.w, 20), "города ещё нет", t.text_dim);
            ui.button(R::new(b.x + b.w / 2 - 80, y + 78, 160, 26), "выбрать город", "gear", Tone::Plain, false, true, Act::OpenTab("agents"));
            return;
        }
        // ответа ещё нет или ошибка
        let msg = crate::weather::status(st, "");
        ui.wrap(PX, R::new(b.x, y, b.w, 40), &msg, if st.weather.err.is_empty() { t.text_dim } else { t.ember }, 2);
        return;
    };
    // место — как его назвал Open-Meteo, справа в шапке
    ui.cv.text_right(ui.f, PX, R::new(b.x, b.y, b.w, if crate::popkit::on(st) { crate::popkit::TILE } else { 20 }), &w.place, if crate::popkit::on(st) { crate::popkit::tokens(ui, &st.set).roles.text_sub } else { t.text_faint });
    ui.cv.icon(crate::weather::icon(w.code, w.day), b.x, y + 4, 6, t.red);
    let face = crate::font::px(48);
    let tw = ui.cv.text(ui.f, face, b.x + 56, y, &crate::weather::deg(w.temp), t.text_hi);
    let tx = b.x + 56 + tw + 16;
    ui.text_in(PX, R::new(tx, y, b.right() - tx, 16), crate::weather::text(w.code), t.text);
    let unit = if st.set.weather_units == "f" { "mph" } else { crate::i18n::tr("км/ч") };
    let lines = [
        crate::tf!("ощущается {}", "feels like {}", "sensação térmica {}", crate::weather::deg(w.feels)),
        crate::tf!("влажность {}%", "humidity {}%", "umidade {}%", w.hum.round() as i32),
        crate::tf!("ветер {} {}", "wind {} {}", "vento {} {}", w.wind.round() as i32, unit),
    ];
    for (i, l) in lines.iter().enumerate() {
        ui.cv.text_in(ui.f, PX, R::new(tx, y + 17 + i as i32 * 17, b.right() - tx, 16), l, if i == 0 { t.text_dim } else { t.text_faint });
    }
    y += 70;
    if !w.days.is_empty() {
        ui.cv.fill(R::new(b.x, y, b.w, 1), t.border);
        y += 8;
        let cw = b.w / w.days.len() as i32;
        for (i, d) in w.days.iter().enumerate() {
            let c = R::new(b.x + i as i32 * cw, y, cw, 60);
            ui.text_center(PX, R::new(c.x, c.y, c.w, 16), crate::weather::day_name(i, d), if i == 0 { t.text } else { t.text_dim });
            ui.cv.icon(crate::weather::icon(d.code, true), c.x + c.w / 2 - 7, c.y + 22, 2, t.red);
            let hl = format!("{} {}", crate::weather::deg(d.hi), crate::weather::deg(d.lo));
            ui.cv.text_center(ui.f, PX, R::new(c.x, c.y + 42, c.w, 16), &hl, t.text_dim);
        }
        y += 68;
    }
    let age = (crate::clock::unix_now().saturating_sub(w.at) / 60) as i32;
    let foot = if !st.weather.err.is_empty() { st.weather.err.clone() } else { crate::tf!("open-meteo.com · {} мин назад", "open-meteo.com · {} min ago", "open-meteo.com · há {} min", age) };
    ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 18), &foot, if st.weather.err.is_empty() { t.text_faint } else { t.ember });
}

// ── календарь ───────────────────────────────────────────────────────────────
fn cal(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let now = crate::clock::local_now();
    let face = font::px(32);
    ui.text(face, b.x, b.y - 2, &crate::clock::clock_text(&now, false), t.text);
    let date = neri_px::i18n::long_date(crate::i18n::tr(crate::clock::RU_DAY_FULL[now.wday as usize]), now.day as u32, (now.mon - 1) as usize, crate::i18n::tr(crate::clock::RU_MON[(now.mon - 1) as usize]));
    ui.text_in(PX, R::new(b.x, b.y + 34, 300, 20), &date, t.text_dim);
    if st.set.hijri {
        let days = crate::widgets::days_from_civil(now.year, now.mon as u32, now.day as u32);
        let hj = crate::hijri::text(days, crate::i18n::code() == "ar");
        // a long month name steps the line down in size instead of being cut
        let mut face = PX;
        while face.px > 11 && ui.w(face, &hj) > 170 {
            face = font::px(face.px - 1);
        }
        ui.text_right(face, R::new(b.x + 120, b.y + 4, 170, 20), &hj, t.text_faint);
    }
    let cr = R::new(b.x, b.y + 66, 290, b.h - 66);
    let acc = if crate::popkit::on(st) { crate::popkit::safe(ui, st, t.red) } else { t.red };
    widgets::HIJRI_SHOWN.with(|h| h.set(st.set.hijri));
    widgets::calendar(ui, st, cr, st.cal_month, acc, true);
    widgets::HIJRI_SHOWN.with(|h| h.set(false));
    // уведомления
    let nx = b.x + 310;
    ui.cv.fill(R::new(nx - 10, b.y, 1, b.h), t.border);
    notif_centre(ui, st, R::new(nx, b.y, b.right() - nx, b.h));
}

/// центр уведомлений: шапка с числом, «не беспокоить», «очистить», поиск и карточки по программам. Одна и та же половина у календаря
/// на баре и у отдельной всплывашки «notifs» (колокольчик на панели задач «стола»)
fn notif_centre(ui: &mut Ui, st: &State, nr: R) {
    let t = ui.t;
    let n = st.notifs.history.len();
    let sub = if n == 0 { String::new() } else { format!("{n}") };
    ui.cv.icon(if crate::notif::dnd_on(&st.set) { "bellx" } else { "bell" }, nr.x, nr.y + 3, 2, t.red);
    // кнопки по ширине своих надписей (в других языках они длиннее), заголовок — в остатке;
    // не влез — остаётся одно число: колокольчик и так говорит, что это уведомления
    let (cw, dw) = (ui.w(PX, "очистить") + 16, ui.w(PX, "не беспокоить") + 16);
    let (cx, dx) = (nr.right() - cw, nr.right() - cw - 4 - dw);
    let title = crate::tf!("уведомления {sub}", "notifications {sub}", "notificações {sub}").trim_end().to_string();
    let tw = dx - 6 - (nr.x + 22);
    let title = if ui.w(PX, &title) <= tw { title } else { sub };
    ui.text_in(PX, R::new(nr.x + 22, nr.y, tw.max(0), 20), &title, t.text);
    ui.button(R::new(dx, nr.y - 2, dw, 24), "не беспокоить", "", Tone::Ghost, crate::notif::dnd_on(&st.set), true, Act::Dnd);
    ui.button(R::new(cx, nr.y - 2, cw, 24), "очистить", "", Tone::Ghost, false, n > 0, Act::NotifClear);
    ui.cv.fill(R::new(nr.x, nr.y + 26, nr.w, 1), t.border);
    let mut y = nr.y + 34;
    // поиск по истории: от четырёх записей (или пока в поле что-то есть)
    let searching = n >= 4 || !st.notif_q.text.is_empty();
    if searching {
        ui.field(R::new(nr.x, y, nr.w, 26), &st.notif_q, "поиск по уведомлениям", st.field_focus == Some("notifq"), false, Act::SField("notifq"));
        y += 34;
    }
    let orb = crate::orbitkit::on(st);
    let fxm = crate::orbitkit::motion(st, "notifs", neri_px::motion::Group::Element);
    if n == 0 {
        // the last rows are still closing: the empty note waits below the room they hold
        let held = if orb {
            crate::listfx::begin(crate::listfx::SLOT_CENTRE);
            let h = crate::listfx::ghosts(ui, crate::listfx::SLOT_CENTRE, None, y, &fxm, neri_px::motion::Group::Element);
            crate::listfx::end(crate::listfx::SLOT_CENTRE, &fxm, neri_px::motion::Group::Element, &mut ui.anim);
            h
        } else {
            0
        };
        y += held;
        neri_px::states::show(ui, R::new(nr.x, y, nr.w, (nr.bottom() - y).clamp(120, 220)), neri_px::states::State::<Act>::empty("bell", "всё тихо", "новые уведомления появятся здесь"));
        return;
    }
    ui.cv.push_clip(R::new(nr.x, y, nr.w, nr.bottom() - y));
    let clip = R::new(nr.x, y, nr.w, nr.bottom() - y);
    if orb {
        crate::listfx::begin(crate::listfx::SLOT_CENTRE);
        y += crate::listfx::ghosts(ui, crate::listfx::SLOT_CENTRE, None, y, &fxm, neri_px::motion::Group::Element);
    }
    // по программам: одна запись — карточка как есть; несколько — заголовок группы с числом и последним уведомлением, щелчок раскрывает
    // найденное: группы без совпадений пропадают, в группе остаются только подходящие
    let q = st.notif_q.text.trim().to_string();
    let found: Vec<bool> = st.notifs.history.iter().map(|x| q.is_empty() || crate::notif::matches_query(x, &q)).collect();
    if !q.is_empty() && !found.iter().any(|f| *f) {
        neri_px::states::empty_lines(ui, R::new(nr.x, y + 10, nr.w, 60), "ничего не нашлось", None);
    }
    for (key, idx) in crate::notif::groups(&st.notifs.history) {
        let idx: Vec<usize> = idx.into_iter().filter(|i| found[*i]).collect();
        if idx.is_empty() {
            continue;
        }
        if y > nr.bottom() {
            break;
        }
        if idx.len() == 1 {
            let note = &st.notifs.history[idx[0]];
            y += fx_row(ui, st, &fxm, clip, 0, y, note.id as u64, centre_h(note), |ui| note_card(ui, st, note, R::new(nr.x, y, nr.w, 0), 0));
            continue;
        }
        let open = st.notif_open.as_deref() == Some(key.as_str());
        let latest = &st.notifs.history[idx[0]];
        let r = R::new(nr.x, y, nr.w, 52);
        if crate::orbitkit::on(st) {
            y += fx_row(ui, st, &fxm, clip, 0, y, crate::listfx::key_of(&key), 58, |ui| group_head_orbit(ui, st, r, &key, latest, idx.len(), open, idx.iter().any(|i| st.notifs.history[*i].critical)));
            if open {
                for i in &idx {
                    let note = &st.notifs.history[*i];
                    y += fx_row(ui, st, &fxm, clip, 14, y, note.id as u64, centre_h(note), |ui| note_card(ui, st, note, R::new(nr.x + 14, y, nr.w - 14, 0), 0));
                }
            }
            continue;
        }
        let hov = ui.hover(r);
        let orb = crate::popkit::on(st);
        if orb {
            crate::popkit::card(ui, st, r, hov);
        } else {
            ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if idx.iter().any(|i| st.notifs.history[*i].critical) { t.ember } else { t.border }));
        }
        ui.zone(r, Act::NotifGroup(key.clone()), Cur::Pointer);
        let mut x = r.x + 8;
        if !latest.icon.is_empty() {
            let icon = latest.icon.clone();
            ui.app_icon(&icon, x, r.y + 6, 16, 1.0);
            x += 22;
        }
        let aw = ui.text_in(PX, R::new(x, r.y + 4, r.w / 2, 18), &key, if orb { crate::popkit::safe(ui, st, t.red) } else { t.red });
        let chip = format!("×{}", idx.len());
        let cw = ui.w(PX, &chip);
        ui.text_in(PX, R::new(x + aw + 8, r.y + 4, cw + 4, 18), &chip, t.ember);
        ui.cv.icon(if open { "down" } else { "right" }, r.right() - 54, r.y + 7, 2, t.text_faint);
        ui.ghost(R::new(r.right() - 24, r.y + 4, 20, 18), "close", Act::NotifGroupDel(key.clone()));
        ui.text_in(PX, R::new(r.x + 8, r.y + 28, r.w - 16, 18), &latest.summary, t.text_dim);
        y += 58;
        if open {
            for i in &idx {
                y += note_card(ui, st, &st.notifs.history[*i], R::new(nr.x + 14, y, nr.w - 14, 0), 0);
            }
        }
    }
    if orb {
        crate::listfx::end(crate::listfx::SLOT_CENTRE, &fxm, neri_px::motion::Group::Element, &mut ui.anim);
    }
    ui.cv.pop_clip();
}

/// the height a card of the centre takes, the gap included (what `note_card_orbit` returns)
fn centre_h(note: &crate::notif::Note) -> i32 {
    (if note.body.is_empty() { 58 } else { 78 }) + 6
}

/// one row of a list in the Orbit look: it draws itself as `draw` says (which returns the height it took) and, while it comes in, opens its room
/// first and fades up after; the room of a row that has just left is held after it and closes (listfx, the element group)
#[allow(clippy::too_many_arguments)]
fn fx_row(ui: &mut Ui, st: &State, m: &neri_px::motion::Motion, clip: R, ind: i32, y: i32, id: u64, h: i32, draw: impl FnOnce(&mut Ui) -> i32) -> i32 {
    if !crate::orbitkit::on(st) {
        return draw(ui);
    }
    let slot = crate::listfx::SLOT_CENTRE;
    let g = neri_px::motion::Group::Element;
    let f = crate::listfx::row(slot, id, h, m, g);
    let below = |ui: &mut Ui, at: i32| crate::listfx::ghosts(ui, slot, Some(id), at, m, g);
    if f.grow >= 1.0 && f.alpha >= 1.0 {
        let adv = draw(ui);
        // what it looks like now, for the moment it is removed (the card without the gap under it)
        if y >= clip.y && y + h - 6 <= clip.bottom() && m.fast(g) > 0.0 {
            crate::listfx::remember(ui, slot, id, R::new(clip.x + ind, y, clip.w - ind, h - 6));
        }
        return adv + below(ui, y + adv);
    }
    ui.anim = true;
    let was = ui.cv.opacity;
    let z0 = ui.zones.len();
    ui.cv.opacity = was * f.alpha;
    let shown = (h as f32 * f.grow).round() as i32;
    ui.cv.push_clip(R::new(clip.x, y.max(clip.y), clip.w, shown.min(clip.bottom() - y.max(clip.y)).max(0)));
    draw(ui);
    ui.cv.pop_clip();
    ui.cv.opacity = was;
    ui.zones.truncate(z0);
    shown + below(ui, y + shown)
}

/// одна карточка уведомления в истории; возвращает занятую высоту с зазором
/// the centre's card (and the group header) in the Orbit look: the card tier of the tokens, the 26 px compact icon box of the spec, the
/// same header and ghost buttons as a toast
fn centre_card(ui: &mut Ui, st: &State, r: R, hot: bool, urgent: bool, sel: bool) {
    use crate::orbitkit as ok;
    let tk = ok::tok(ui, st);
    let rad = tk.radii.md;
    crate::widgetpanel::round_fill(ui, r, rad, if hot { tk.glass.card_hover } else { tk.glass.card });
    crate::widgetpanel::round_ring(ui, r, rad, 1, if urgent { ui.t.err.alpha(0.85) } else if hot { tk.border.glass_hover } else { tk.border.soft });
    if sel {
        crate::widgetpanel::round_ring(ui, r, rad, 2, tk.border.focus);
    }
}

fn centre_icon(ui: &mut Ui, st: &State, r: R, icon: &str, urgent: bool) {
    use crate::orbitkit as ok;
    let tk = ok::tok(ui, st);
    let hold = R::new(r.x + 10, r.y + 10, 26, 26);
    ok::holder(ui, st, hold, if urgent { ui.t.err.alpha(0.16) } else { tk.roles.surface.alpha(0.85) });
    if icon.is_empty() {
        ok::glyph(ui, "bell", hold, 14, if urgent { ui.t.err } else { tk.roles.icon_active() });
    } else {
        let g = ok::centre(hold, 16, 16);
        let icon = icon.to_string();
        ui.app_icon(&icon, g.x, g.y, 16, 1.0);
    }
}

#[allow(clippy::too_many_arguments)]
fn group_head_orbit(ui: &mut Ui, st: &State, r: R, key: &str, latest: &crate::notif::Note, n: usize, open: bool, urgent: bool) -> i32 {
    use crate::orbitkit as ok;
    let tk = ok::tok(ui, st);
    let hov = ui.hover(r);
    centre_card(ui, st, r, hov, urgent, false);
    ui.zone(r, Act::NotifGroup(key.to_string()), Cur::Pointer);
    centre_icon(ui, st, r, &latest.icon, urgent);
    let tx = r.x + 10 + 26 + 8;
    let aw = ui.text_in(ok::caption(), R::new(tx, r.y + 9, r.w / 2, 18), key, if urgent { crate::popkit::safe(ui, st, ui.t.err) } else { crate::popkit::safe(ui, st, tk.roles.accent) });
    let chip = format!("×{n}");
    let cw = ui.w(ok::micro(), &chip);
    ui.text_in(ok::micro(), R::new(tx + aw + 8, r.y + 9, cw + 4, 18), &chip, crate::popkit::safe_to(ui, st, tk.roles.text_sub, 10.0));
    ok::glyph(ui, if open { "down" } else { "right" }, R::new(r.right() - 2 * ok::BTN - 8, r.y + 4, ok::BTN, ok::BTN), neri_px::tokens::size::GLYPH, tk.roles.text_sub);
    ok::icon_button(ui, st, R::new(r.right() - ok::BTN - 4, r.y + 4, ok::BTN, ok::BTN), "close", Act::NotifGroupDel(key.to_string()), tk.roles.text_sub, ui.t.text_hi);
    ui.text_in(ok::body(), R::new(tx, r.y + 30, r.right() - 14 - tx, 22), &latest.summary, crate::popkit::safe(ui, st, tk.roles.text_sub));
    58
}

fn note_card_orbit(ui: &mut Ui, st: &State, note: &crate::notif::Note, at: R) -> i32 {
    use crate::orbitkit as ok;
    let tk = ok::tok(ui, st);
    let ch = centre_h(note) - 6;
    let r = R::new(at.x, at.y, at.w, ch);
    centre_card(ui, st, r, ui.hover(r), note.critical, st.notif_sel == Some(note.id));
    ui.zone(r, Act::NotifClick(note.id), Cur::Pointer);
    centre_icon(ui, st, r, &note.icon, note.critical);
    let tx = r.x + 10 + 26 + 8;
    // the ghost buttons from the right end; the header text stops before them
    let mut bx = r.right() - ok::BTN - 4;
    let mut btns = vec![("close", Act::NotifDel(note.id)), ("clock", Act::NotifSnooze(note.id)), ("bell-off", Act::NotifMute(note.id))];
    if note.actions.iter().any(|a| a.0 == "inline-reply") {
        btns.push(("send", Act::NotifAction(note.id, "inline-reply".into())));
    }
    let left_of_buttons = bx - ok::BTN * (btns.len() as i32 - 1);
    for (icon, act) in btns {
        ok::icon_button(ui, st, R::new(bx, r.y + 4, ok::BTN, ok::BTN), icon, act, tk.roles.text_sub, ui.t.text_hi);
        bx -= ok::BTN;
    }
    let app = if note.app.is_empty() { crate::i18n::tr("система").to_string() } else { note.app.clone() };
    let aw = ui.text_in(ok::caption(), R::new(tx, r.y + 9, (left_of_buttons - tx - 40).max(0), 18), &app, if note.critical { crate::popkit::safe(ui, st, ui.t.err) } else { crate::popkit::safe(ui, st, tk.roles.accent) });
    ui.text_in(ok::micro(), R::new(tx + aw + 8, r.y + 9, 60, 18), &note.time, crate::popkit::safe_to(ui, st, tk.roles.text_sub, 10.0));
    ui.text_in(ok::title(), R::new(tx, r.y + 30, r.right() - 14 - tx, 22), &note.summary, ui.t.text_hi);
    if !note.body.is_empty() {
        ui.text_in(ok::small(), R::new(tx, r.y + 52, r.right() - 14 - tx, 20), &note.body.replace('\n', " "), crate::popkit::safe(ui, st, tk.roles.text_sub));
    }
    ch + 6
}

fn note_card(ui: &mut Ui, st: &State, note: &crate::notif::Note, at: R, _depth: i32) -> i32 {
    if crate::orbitkit::on(st) {
        return note_card_orbit(ui, st, note, at);
    }
    let t = ui.t;
    let _ = st;
    let ch = if note.body.is_empty() { 52 } else { 70 };
    let r = R::new(at.x, at.y, at.w, ch);
    let hov = ui.hover(r);
    let sel = st.notif_sel == Some(note.id);
    if note.critical || !crate::notifcentre::paint(ui, st, r) {
        ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if note.critical { t.ember } else { t.border }));
    }
    if sel {
        // выбранная клавишами: рамка акцентом в 2 px
        ui.cv.outline(r, t.red, 2);
    }
    ui.zone(r, Act::NotifClick(note.id), Cur::Pointer);
    let mut x = r.x + 8;
    if !note.icon.is_empty() {
        let icon = note.icon.clone();
        ui.app_icon(&icon, x, r.y + 6, 16, 1.0);
        x += 22;
    }
    let app = if note.app.is_empty() { "система".to_string() } else { note.app.to_lowercase() };
    let aw = ui.text_in(PX, R::new(x, r.y + 4, r.w / 2, 18), &app, if crate::popkit::on(st) { crate::popkit::safe(ui, st, t.red) } else { t.red });
    ui.text_in(PX, R::new(x + aw + 8, r.y + 4, 60, 18), &note.time, t.text_faint);
    ui.ghost(R::new(r.right() - 24, r.y + 4, 20, 18), "close", Act::NotifDel(note.id));
    ui.ghost(R::new(r.right() - 46, r.y + 4, 20, 18), "clock", Act::NotifSnooze(note.id));
    ui.ghost(R::new(r.right() - 68, r.y + 4, 20, 18), "bellx", Act::NotifMute(note.id));
    if note.actions.iter().any(|a| a.0 == "inline-reply") {
        ui.ghost(R::new(r.right() - 90, r.y + 4, 20, 18), "send", Act::NotifAction(note.id, "inline-reply".into()));
    }
    ui.text_in(PX, R::new(r.x + 8, r.y + 26, r.w - 16, 18), &note.summary, t.text);
    if !note.body.is_empty() {
        ui.text_in(PX, R::new(r.x + 8, r.y + 46, r.w - 16, 18), &note.body.replace('\n', " "), t.text_dim);
    }
    ch + 6
}

// ── звук ────────────────────────────────────────────────────────────────────
/// the mute button left of a volume slider: 28 x 28 in the Orbit look (the hit target floor), 26 x 22 in the pixel looks
fn mute_btn(st: &State, x: i32, y: i32) -> R {
    if crate::popkit::on(st) {
        R::new(x, y + 16, 28, 28)
    } else {
        R::new(x, y + 18, 26, 22)
    }
}

fn sound(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let a = &st.audio;
    let sink = a.sinks.iter().find(|s| s.name == a.sink).map(|s| crate::audio::label(&st.set, s)).unwrap_or_default();
    let mut y = head(ui, st, b, "speaker", "звук", &sink);
    // выход
    ui.button(mute_btn(st, b.x, y), "", if a.muted { "mute" } else { "speaker" }, Tone::Ghost, a.muted, true, Act::VolMute);
    let v = if a.muted { "тишина".to_string() } else { format!("{:.0}%", a.volume * 100.0) };
    slide(ui, st, R::new(b.x + 34, y, b.w - 34, 40), "громкость", a.volume.min(1.0) as f32, &v, Act::VolSlider);
    y += 50;
    y = devices(ui, st, b, y, "выход", (&a.sinks, &a.sink), Act::Sink);
    // разъём того же выхода: колонки сзади или наушники спереди
    if let Some(s) = sink_ports(st) {
        let rows: Vec<(&str, String)> = s.ports.iter().map(|p| (p.name.as_str(), p.desc.clone())).collect();
        y = pick(ui, st, b, y, "разъём", (&rows, &s.port), |p| Act::SinkPort(s.name.clone(), p));
    }
    // микрофон
    ui.button(mute_btn(st, b.x, y), "", if a.mic_muted { "mute" } else { "mic" }, Tone::Ghost, a.mic_muted, true, Act::MicMute);
    let mv = if a.mic_muted { "выкл".to_string() } else { format!("{:.0}%", a.mic * 100.0) };
    slide(ui, st, R::new(b.x + 34, y, b.w - 34, 40), "микрофон", a.mic.min(1.0) as f32, &mv, Act::MicSlider);
    y += 54;
    y = devices(ui, st, b, y, "вход", (&a.sources, &a.source), Act::Source);
    // программы
    if !a.streams.is_empty() {
        if crate::popkit::on(st) {
            crate::popkit::caption(ui, st, b.x, y, b.w, "программы");
        } else {
            ui.text_in(PX, R::new(b.x, y, b.w, 20), "программы", t.text_dim);
        }
        y += 26;
        for s in a.streams.iter().take(6) {
            let icon = crate::icons::icon_for(&st.apps, &s.icon.to_lowercase());
            ui.app_icon(&icon, b.x + 4, y + 20, 16, if s.muted { 0.4 } else { 1.0 });
            let label = if s.title.is_empty() || s.title == s.app { s.app.clone() } else { format!("{} — {}", s.app, s.title) };
            let v = if s.muted { "тихо".to_string() } else { format!("{:.0}%", s.vol * 100.0) };
            slide(ui, st, R::new(b.x + 34, y, b.w - 34 - 30, 40), &label, s.vol.min(1.0) as f32, &v, Act::AppVol(s.idx));
            ui.ghost(if crate::popkit::on(st) { R::new(b.right() - 28, y + 16, 28, 28) } else { R::new(b.right() - 24, y + 18, 24, 22) }, if s.muted { "mute" } else { "speaker" }, Act::AppMute(s.idx));
            y += 46;
        }
    }
    // музыка — здесь, только если ей больше негде быть (бар по умолчанию без `media`)
    if sound_media(st) {
        ui.cv.fill(R::new(b.x, y, b.w, 1), t.border);
        y += 10;
        widgets::media_card(ui, st, R::new(b.x, y, b.w, 150), &st.set.media_viz, t.red, true, true);
    }
    ui.button(R::new(b.x, b.bottom() - 28, b.w, 28), "микшер pavucontrol", "speaker", Tone::Plain, false, true, Act::Pavu);
}

/// выбор устройства (выход или микрофон), когда их больше одного
pub(crate) fn devices(ui: &mut Ui, st: &State, b: R, y: i32, title: &str, (list, cur): (&[crate::audio::Dev], &str), act: fn(String) -> Act) -> i32 {
    let rows: Vec<(&str, String)> = list.iter().map(|d| (d.name.as_str(), crate::audio::label(&st.set, d))).collect();
    pick(ui, st, b, y, title, (&rows, cur), act)
}

/// выход по умолчанию, когда у него есть из чего выбрать разъём
pub(crate) fn sink_ports(st: &State) -> Option<&crate::audio::Dev> {
    st.audio.sinks.iter().find(|s| s.name == st.audio.sink).filter(|s| s.ports.len() > 1)
}

/// список «одно из» (имя, подпись), когда строк больше одной: не больше пяти
pub(crate) fn pick(ui: &mut Ui, st: &State, b: R, mut y: i32, title: &str, (rows, cur): (&[(&str, String)], &str), act: impl Fn(String) -> Act) -> i32 {
    if rows.len() < 2 {
        return y;
    }
    let t = ui.t;
    if crate::popkit::on(st) {
        y = crate::popkit::caption(ui, st, b.x, y, b.w, title) + 2;
        for (name, label) in rows.iter().take(5) {
            crate::popkit::choice(ui, st, R::new(b.x, y, b.w, neri_px::tokens::size::CHOICE_H), label, *name == cur, act(name.to_string()));
            y += neri_px::tokens::size::CHOICE_H + 2;
        }
        return y + 6;
    }
    ui.text_in(PX, R::new(b.x, y, b.w, 20), title, t.text_dim);
    y += 24;
    for (name, label) in rows.iter().take(5) {
        let on = *name == cur;
        let r = R::new(b.x, y, b.w, 24);
        ui.button(r, "", "", Tone::Ghost, on, true, act(name.to_string()));
        ui.cv.fill(R::new(r.x + 8, r.cy() - 3, 6, 6), if on { t.ember } else { t.border });
        ui.text_in(PX, R::new(r.x + 22, r.y, r.w - 26, r.h), label, if on { t.text_hi } else { t.text });
        y += 26;
    }
    y + 6
}

/// плеер во всплывашке звука: что-то играет, а модуля `media` в баре и виджета музыки нет (#10
/// развёл их, но у бара по умолчанию плеер был только здесь)
pub fn sound_media(st: &State) -> bool {
    !st.media.title.is_empty() && !st.set.media_placed()
}

// ── музыка ──────────────────────────────────────────────────────────────────
// модуль `media`: только плеер; громкость — у модуля звука (#10)
/// перемешивание и повтор (BN3) посередине строки времени; только то, что плеер умеет; включённое — подсвечено
fn media_modes(ui: &mut Ui, m: &crate::media::MediaState, cx: i32, y: i32) {
    let t = ui.t;
    let both = m.shuffle.is_some() && !m.looping.is_empty();
    let mut x = if both { cx - 30 } else { cx - 13 };
    if let Some(on) = m.shuffle {
        ui.button(R::new(x, y - 2, 26, 22), "", "shuffle", Tone::Ghost, on, true, Act::MediaShuffle);
        x += 34;
    }
    if !m.looping.is_empty() {
        let on = m.looping != "None";
        ui.button(R::new(x, y - 2, 26, 22), "", "repeat", Tone::Ghost, on, true, Act::MediaLoop);
        if m.looping == "Track" {
            // один трек: маленькая «1» в углу
            ui.cv.text_in(ui.f, crate::font::px(10), R::new(x + 18, y - 4, 10, 10), "1", t.ember);
        }
    }
}

fn media(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let m = &st.media;
    let view = media_view(st);
    // шапка: справа — какой вид (щелчок — следующий), между — имя плеера
    let name = crate::widgets::name_of(crate::config::MEDIA_VIEWS, &st.set.media_view);
    let bw = ui.w(PX, name) + 20;
    let mut y = head(ui, st, b, "music", "музыка", "");
    let tw = ui.w(PX, "музыка");
    let lead = if crate::popkit::on(st) { crate::popkit::TILE + 16 } else { 30 };
    // в новой шапке плитка выше строки: подписи справа центруются по плитке, а не липнут к верху
    let hh = if crate::popkit::on(st) { crate::popkit::TILE } else { 20 };
    let by = b.y + (hh - 22) / 2;
    let nr = R::new(b.x + lead + tw, b.y, b.w - bw - 40 - tw, hh);
    let n = st.players.len();
    if n > 1 {
        // плееров несколько: имя — переключатель (ЛКМ — следующий, ПКМ — прошлый), «2/3» — который (#24)
        let k = st.players.iter().position(|p| p.inst == m.inst).map_or(1, |i| i + 1);
        let label = format!("{} {k}/{n}", m.player);
        let lw = (ui.w(PX, &label) + 16).min(nr.w);
        ui.button(R::new(nr.x - 8, by, lw, 22), &label, "", Tone::Ghost, false, true, Act::MediaPlayer);
    } else {
        ui.cv.text_in(ui.f, PX, nr, &m.player, t.text_faint);
    }
    ui.button(R::new(b.right() - bw, by, bw, 22), name, "", Tone::Ghost, false, true, Act::MediaView);
    // обложка с эквалайзером; без эквалайзера и в остальных видах — строка плеера высотой в обложку
    let viz = if view == "cover" { st.set.media_viz.as_str() } else { "off" };
    let art = matches!(view, "cover" | "both");
    if viz != "off" {
        widgets::media_card(ui, st, R::new(b.x, y, b.w, 150), viz, t.red, true, art);
        y += 156;
    } else {
        widgets::media_card(ui, st, R::new(b.x, y, b.w, 94), "off", t.red, true, art);
        y += 70;
    }
    if m.length > 0.0 {
        // время: где сейчас (или куда тянут) и сколько всего
        let at = st.seek.map(|f| f as f64 * m.length).unwrap_or(m.now_pos());
        ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w / 2, 20), &neri_px::clock(at), if st.seek.is_some() { t.red } else { t.text_dim });
        ui.cv.text_right(ui.f, PX, R::new(b.x, y, b.w, 20), &neri_px::clock(m.length), t.text_faint);
        media_modes(ui, m, b.x + b.w / 2, y);
        y += 24;
    } else if m.shuffle.is_some() || !m.looping.is_empty() {
        media_modes(ui, m, b.x + b.w / 2, y);
        y += 24;
    }
    match view {
        "lyrics" => lyrics(ui, st, R::new(b.x, y, b.w, LYR_TALL)),
        "both" => lyrics(ui, st, R::new(b.x, y, b.w, LYR_SHORT)),
        _ if lyrics_none(st) => {
            neri_px::states::show(ui, R::new(b.x, y, b.w, 56), neri_px::states::State::<Act>::empty("lyrics", "текста не нашлось", "").size(neri_px::states::Size::Compact));
        }
        _ => {}
    }
}

/// текст песни: с метками времени — звучащая строка в акценте и держится на трети высоты,
/// спетые — тусклее; простой текст листается вместе с треком
fn lyrics(ui: &mut Ui, st: &State, r: R) {
    let t = ui.t;
    let ly = &st.lyrics;
    ui.cv.fill(R::new(r.x, r.y, r.w, 1), t.border);
    let r = R::new(r.x, r.y + 8, r.w, r.h - 12);
    if !ly.done {
        ui.text_in(PX, R::new(r.x, r.y, r.w, 20), "ищу текст…", t.text_faint);
        return;
    }
    // строки по ширине: (номер строки текста, кусок); текст — как есть, без перевода
    let lh = ui.f.line(PX) + 6;
    let mut rows: Vec<(usize, String)> = vec![];
    for (i, l) in ly.lines.iter().enumerate() {
        // пустая строка (проигрыш) — один пустой ряд: wrap("") сам отдаёт [""]
        for part in ui.f.wrap(PX, &l.text, r.w - 8, 3) {
            rows.push((i, part));
        }
    }
    let vis = (r.h / lh).max(1) as usize;
    let pos = st.media.now_pos();
    let cur = ly.now(pos);
    let first = match cur {
        Some(c) => rows.iter().position(|(i, _)| *i == c).unwrap_or(0).saturating_sub(vis / 3),
        None if ly.synced => 0,
        None => {
            let k = if st.media.length > 0.0 { (pos / st.media.length).clamp(0.0, 1.0) } else { 0.0 };
            (rows.len().saturating_sub(vis) as f64 * k) as usize
        }
    };
    let first = first.min(rows.len().saturating_sub(vis));
    ui.cv.push_clip(r);
    for (k, (i, s)) in rows.iter().skip(first).take(vis).enumerate() {
        let c = match cur {
            Some(c) if *i == c => t.red,
            Some(c) if *i < c => t.text_faint,
            _ => t.text_dim,
        };
        // звучит проигрыш: на месте строки — многоточие
        let s = if s.is_empty() && cur == Some(*i) { "…" } else { s.as_str() };
        ui.cv.text_in(ui.f, PX, R::new(r.x + 4, r.y + k as i32 * lh, r.w - 8, lh), s, c);
    }
    ui.cv.pop_clip();
}

// ── трей ────────────────────────────────────────────────────────────────────
// trayMode = arrow: в баре одна стрелка, программы — здесь. ЛКМ, ПКМ, СКМ и колесо — как у значка
// в баре; меню программы открывается под её строкой
pub fn tray_items(st: &State) -> impl Iterator<Item = &crate::dbus::TrayItem> {
    // сеть показывает модуль `net`: апплет сети в трее её повторял бы (#16)
    let net = st.set.on_bar("net");
    st.tray.iter().filter(move |i| i.status != "Passive" && !(net && i.net_applet()))
}

fn tray(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let n = tray_items(st).count();
    let mut y = head(ui, st, b, "menu", "трей", &n.to_string());
    if n == 0 {
        ui.text_in(PX, R::new(b.x, y, b.w, 28), "в трее никого", t.text_faint);
        return;
    }
    for it in tray_items(st).take(12) {
        let r = R::new(b.x, y, b.w, if crate::popkit::on(st) { neri_px::tokens::size::ROW_H } else { 28 });
        if crate::popkit::on(st) {
            crate::popkit::card(ui, st, r, ui.hover(r));
            ui.zone(r, Act::Tray(it.service.clone()), Cur::Pointer);
        } else {
            ui.button(r, "", "", Tone::Ghost, false, true, Act::Tray(it.service.clone()));
        }
        crate::bar::tray_icon(ui, it, r.x + 6, r.cy() - 8, st.set.tray_pixel);
        // имя даёт сама программа: как есть, без перевода
        let name = if it.title.is_empty() { it.icon.as_str() } else { it.title.as_str() };
        let name = if name.is_empty() { it.service.as_str() } else { name };
        let hov = ui.hover(r);
        ui.cv.text_in(ui.f, PX, R::new(r.x + 30, r.y, r.w - 46, r.h), name, if hov { t.text_hi } else { t.text });
        if it.status == "NeedsAttention" {
            if crate::popkit::on(st) {
                crate::popkit::fill(ui, R::new(r.right() - 14, r.cy() - 3, 6, 6), 3, t.ember);
            } else {
                ui.cv.fill(R::new(r.right() - 12, r.cy() - 2, 4, 4), t.ember);
            }
        }
        y += if crate::popkit::on(st) { TRAY_STEP } else { 32 };
    }
}

// ── сеть ────────────────────────────────────────────────────────────────────
fn net(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.sys;
    let sub = if s.online { s.ip.clone() } else { "нет сети".to_string() };
    let mut y = head(ui, st, b, "net", "сеть", &sub);
    if st.net.active.is_empty() {
        if st.net.loaded {
            neri_px::states::show(ui, R::new(b.x, y, b.w, 56), neri_px::states::State::<Act>::offline("не подключено", "").size(neri_px::states::Size::Compact));
        } else {
            neri_px::states::skeleton(ui, R::new(b.x, y, b.w, 48), 1);
        }
        y += 60;
    }
    for (name, kind, dev) in &st.net.active {
        if crate::popkit::on(st) {
            crate::popkit::fill(ui, R::new(b.x, y + 7, 6, 6), 3, t.ok);
        } else {
            ui.cv.fill(R::new(b.x, y + 7, 6, 6), t.ok);
        }
        ui.text_in(PX, R::new(b.x + 14, y, b.w - 120, 20), name, t.text);
        ui.text_right(PX, R::new(b.x, y, b.w, 20), &format!("{kind} · {dev}"), if crate::popkit::on(st) { crate::popkit::tokens(ui, &st.set).roles.text_sub } else { t.text_faint });
        y += 22;
    }
    y += 6;
    if orbit_view(ui, st, b, st.net.wifi_present && st.net.wifi_on) {
        switch(ui, st, R::new(b.x, y, 140, 26), "wi-fi", st.net.wifi_on, Act::Wifi(!st.net.wifi_on));
        ui.button(R::new(b.right() - 110, y, 110, 24), "искать", "search", Tone::Ghost, false, !st.net.busy, Act::WifiRescan);
        y += 34;
        if !st.net.msg.is_empty() {
            ui.text_in(PX, R::new(b.x, y - 4, b.w, 20), &st.net.msg, if st.net.busy { t.text_dim } else { t.warn });
            y += 24;
        }
        let k = crate::popkit::tokens(ui, &st.set).roles;
        let planets: Vec<crate::popkit::Planet> = st.net.nets.iter().take(30).map(|n| crate::popkit::Planet { label: n.ssid.clone(), icon: if n.secure { "lock" } else { "wifi" }, ink: if n.signal >= 70 { k.accent } else if n.signal >= 40 { k.accent2 } else { k.warning }, on: n.active, act: Act::WifiNet(n.ssid.clone()) }).collect();
        let name = st.net.active.first().map(|a| a.0.clone()).unwrap_or_default();
        crate::popkit::orbits(ui, st, R::new(b.x, y, b.w, ORBIT_H), ("wifi", &name), &planets);
        ui.button(R::new(b.x, b.bottom() - 28, b.w, 28), "все подключения", "gear", Tone::Plain, false, true, Act::NetEditor);
        return;
    }
    // ↓↑ график
    let full = s.h_rx.max().max(s.h_tx.max()).max(64.0 * 1024.0);
    let rx: Vec<f32> = s.h_rx.tail(120).iter().map(|v| v / full).collect();
    let tx: Vec<f32> = s.h_tx.tail(120).iter().map(|v| v / full).collect();
    let w1 = ui.text_in(PX, R::new(b.x, y, 160, 20), &crate::tf!("↓ {}/с", "↓ {}/s", "↓ {}/s", crate::sys::rate(s.rx)), if crate::popkit::on(st) { crate::popkit::safe(ui, st, t.red) } else { t.red });
    ui.text_in(PX, R::new(b.x + w1 + 16, y, 160, 20), &crate::tf!("↑ {}/с", "↑ {}/s", "↑ {}/s", crate::sys::rate(s.tx)), t.text_dim);
    ui.text_right(PX, R::new(b.x, y, b.w, 20), &crate::tf!("пик {}/с", "peak {}/s", "pico {}/s", crate::sys::rate(full as f64)), if crate::popkit::on(st) { crate::popkit::tokens(ui, &st.set).roles.text_sub } else { t.text_faint });
    y += 24;
    let gr = R::new(b.x, y, b.w, 90);
    if crate::popkit::on(st) {
        crate::popkit::card(ui, st, gr, false);
    } else {
        ui.cv.pxbox(gr, &BoxStyle::new(t.code_bg, t.border));
    }
    widgets::graph(ui, gr.inset(6), &rx, "line", "scroll", st.sys_phase(), t.red, Some((&tx, t.text_dim)));
    y += 100;
    // Wi-Fi
    if st.net.wifi_present {
        switch(ui, st, R::new(b.x, y, 140, 26), "wi-fi", st.net.wifi_on, Act::Wifi(!st.net.wifi_on));
        if st.net.wifi_on {
            ui.button(R::new(b.right() - 110, y, 110, 24), "искать", "search", Tone::Ghost, false, !st.net.busy, Act::WifiRescan);
        }
        y += 34;
        if !st.net.msg.is_empty() {
            let c = if st.net.busy { t.text_dim } else { t.warn };
            ui.text_in(PX, R::new(b.x, y - 4, b.w, 20), &st.net.msg, c);
            y += 24;
        }
        if st.net.wifi_on {
            for n in st.net.nets.iter().take(8) {
                let r = R::new(b.x, y, b.w, if crate::popkit::on(st) { neri_px::tokens::size::ROW_H } else { 26 });
                if crate::popkit::on(st) {
                    wifi_row(ui, st, r, n);
                    y += WIFI_STEP;
                    if st.wifi_target == n.ssid {
                        let focused = st.field_focus == Some("wifi");
                        let rad = ui.cv.style.radius;
                        ui.cv.style.radius = crate::popkit::tokens(ui, &st.set).radii.sm.clamp(0, 255) as u8;
                        ui.field(R::new(b.x + 30, y, b.w - 130, 30), &st.wifi_pass, "пароль", focused, true, Act::SField("wifi"));
                        ui.cv.style.radius = rad;
                        ui.button(R::new(b.right() - 92, y + 2, 92, 26), "войти", "check", Tone::Primary, false, true, Act::WifiNet(n.ssid.clone()));
                        y += 44;
                    }
                    continue;
                }
                ui.button(r, "", "", Tone::Ghost, n.active, !st.net.busy, Act::WifiNet(n.ssid.clone()));
                // сила сигнала — 4 столбика
                for k in 0..4 {
                    let on = n.signal as i32 > k * 25;
                    ui.cv.fill(R::new(r.x + 6 + k * 4, r.y + 18 - k * 3, 3, 3 + k * 3), if on { if n.active { t.ember } else { t.red } } else { t.border });
                }
                ui.text_in(PX, R::new(r.x + 30, r.y, r.w - 90, r.h), &n.ssid, if n.active { t.text_hi } else { t.text });
                if n.secure {
                    ui.cv.icon("lock", r.right() - 40, r.cy() - 7, 2, if n.active { t.text_hi } else if n.known { t.text_dim } else { t.text_faint });
                }
                // K-12: on the connected (accent-filled) row the faint role was 1.9:1; the row's own text colour is used there
                ui.text_right(PX, R::new(r.x, r.y, r.w - 4, r.h), &format!("{}", n.signal), if n.active { t.text_hi } else { t.text_faint });
                y += 28;
                if st.wifi_target == n.ssid {
                    let focused = st.field_focus == Some("wifi");
                    ui.field(R::new(b.x + 30, y, b.w - 130, 30), &st.wifi_pass, "пароль", focused, true, Act::SField("wifi"));
                    ui.button(R::new(b.right() - 92, y + 2, 92, 26), "войти", "check", Tone::Primary, false, true, Act::WifiNet(n.ssid.clone()));
                    y += 44;
                }
            }
        }
    }
    ui.button(R::new(b.x, b.bottom() - 28, b.w, 28), "все подключения", "gear", Tone::Plain, false, true, Act::NetEditor);
}

// ── bluetooth ───────────────────────────────────────────────────────────────
fn bt(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.bt;
    let conn = s.devices.iter().filter(|d| d.connected).count();
    let sub = if !s.present { "нет адаптера".to_string() } else if conn > 0 { crate::tf!("подключено {conn}", "{conn} connected", "{conn} conectados") } else { String::new() };
    let mut y = head(ui, st, b, "bt", "bluetooth", &sub);
    if !s.present {
        neri_px::states::show(ui, R::new(b.x, y, b.w, (b.bottom() - y).clamp(120, 200)), neri_px::states::State::<Act>::unavailable("bt", "адаптер не найден", "в машине нет bluetooth или не запущена служба bluez"));
        return;
    }
    let orbits = orbit_view(ui, st, b, s.powered);
    switch(ui, st, R::new(b.x, y, 160, 26), "включён", s.powered, Act::BtPower(!s.powered));
    if s.powered {
        ui.button(R::new(b.right() - 110, y, 110, 24), if s.discovering { "ищу…" } else { "искать" }, "search", Tone::Ghost, s.discovering, !s.discovering, Act::BtScan);
    }
    y += 36;
    if !s.msg.is_empty() {
        ui.text_in(PX, R::new(b.x, y - 4, b.w, 20), &s.msg, t.warn);
        y += 24;
    }
    if orbits {
        let k = crate::popkit::tokens(ui, &st.set).roles;
        let planets: Vec<crate::popkit::Planet> = s.devices.iter().take(30).enumerate().map(|(i, d)| crate::popkit::Planet { label: d.name.clone(), icon: d.icon7(), ink: if i % 2 == 0 { k.accent } else { k.accent2 }, on: d.connected, act: Act::BtDev(d.path.clone()) }).collect();
        crate::popkit::orbits(ui, st, R::new(b.x, y, b.w, ORBIT_H), ("bt", &crate::tf!("подключено {conn}", "{conn} connected", "{conn} conectados")), &planets);
        ui.button(R::new(b.x, b.bottom() - 28, b.w, 28), "все устройства", "gear", Tone::Plain, false, true, Act::BtSettings);
        return;
    }
    if !s.powered {
        neri_px::states::show(ui, R::new(b.x, y, b.w, 56), neri_px::states::State::<Act>::unavailable("bt", "выключен", "").size(neri_px::states::Size::Compact));
    } else if s.devices.is_empty() {
        neri_px::states::show(ui, R::new(b.x, y, b.w, 56), neri_px::states::State::<Act>::empty("bt", "устройств нет", "нажми «искать»").size(neri_px::states::Size::Compact));
    }
    if s.powered {
        for d in s.devices.iter().take(8) {
            let r = R::new(b.x, y, b.w, if crate::popkit::on(st) { neri_px::tokens::size::ROW_H } else { 30 });
            let st_txt = if s.busy == d.path { "подождите…".to_string() } else if d.connected { "подключено".to_string() } else if d.paired { "сопряжено".to_string() } else { "новое".to_string() };
            let st_txt = match d.battery {
                Some(p) => format!("{p}% · {}", crate::i18n::tr(&st_txt)),
                None => st_txt,
            };
            if crate::popkit::on(st) {
                crate::popkit::row(ui, st, r, d.icon7(), &d.name, &st_txt, d.connected, true, Act::BtDev(d.path.clone()));
            } else {
                ui.button(r, "", "", Tone::Ghost, d.connected, true, Act::BtDev(d.path.clone()));
                ui.cv.icon(d.icon7(), r.x + 8, r.cy() - 7, 2, if d.connected { t.ember } else { t.text_dim });
                ui.text_in(PX, R::new(r.x + 30, r.y, r.w - 130, r.h), &d.name, if d.connected { t.text_hi } else { t.text });
                ui.text_right(PX, R::new(r.x, r.y, r.w - 8, r.h), &st_txt, t.text_faint);
            }
            y += if crate::popkit::on(st) { BT_STEP } else { 34 };
        }
    }
    ui.button(R::new(b.x, b.bottom() - 28, b.w, 28), "все устройства", "gear", Tone::Plain, false, true, Act::BtSettings);
}

// ── профиль питания ─────────────────────────────────────────────────────────
fn profile(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let p = &st.prof;
    // активный профиль — подсвечен в списке ниже: в шапке он только повторялся бы (и не влезал)
    let mut y = head(ui, st, b, p.icon(), "профиль питания", "");
    if let Some(bat) = st.sys.bat {
        // заряд, состояние и сколько осталось — то, что ноутбуку важнее профиля
        let col = if bat.charging || bat.plugged { t.ok } else if bat.pct <= 15 { t.ember } else { t.red };
        ui.cv.battery(b.x, y + 3, 2, bat.pct as f32 / 100.0, neri_px::gfx::BatteryColors { body: t.text_dim, fill: col, empty: t.surface_hi.lerp(t.border, 0.45) });
        let state = if bat.charging { "заряжается" } else if bat.plugged { "от сети" } else { "от батареи" };
        let w = ui.text_in(PX, R::new(b.x + 30, y, 60, 20), &format!("{}%", bat.pct), t.text);
        ui.text_in(PX, R::new(b.x + 30 + w + 10, y, b.w - 140, 20), state, if crate::popkit::on(st) { crate::popkit::tokens(ui, &st.set).roles.text_sub } else { t.text_dim });
        if let Some(m) = bat.mins {
            let left = if m >= 60 { crate::tf!("{} ч {} мин", "{} h {} min", "{} h {} min", m / 60, m % 60) } else { crate::tf!("{} мин", "{} min", "{} min", m) };
            ui.text_right(PX, R::new(b.x, y, b.w, 20), &left, t.text_faint);
        }
        y += 40;
    }
    if !p.present {
        ui.wrap(PX, R::new(b.x, y, b.w, 60), "power-profiles-daemon не запущен: установи его и включи (systemctl enable --now power-profiles-daemon)", t.text_faint, 3);
        return;
    }
    for (k, icon, text) in crate::profile::KINDS {
        let have = p.list.iter().any(|l| l == k);
        let r = R::new(b.x, y, b.w, if crate::popkit::on(st) { neri_px::tokens::size::ROW_H } else { 30 });
        let on = p.active == *k;
        if crate::popkit::on(st) {
            crate::popkit::row(ui, st, r, icon, text, "", on, have, Act::Prof(k.to_string()));
            if on {
                crate::popkit::icon_in(ui, "check", R::new(r.right() - 30, r.y, 22, r.h), neri_px::tokens::size::GLYPH, crate::popkit::tokens(ui, &st.set).roles.accent);
            }
        } else {
            ui.button(r, text, icon, Tone::Ghost, on, have, Act::Prof(k.to_string()));
            if on {
                ui.cv.icon("check", r.right() - 22, r.cy() - 7, 2, t.ember);
            }
        }
        y += 36;
    }
    if !p.degraded.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("урезано: {}", "limited: {}", "limitado: {}", p.degraded), t.ember);
    }
}

// ── система ─────────────────────────────────────────────────────────────────
fn sys(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.sys;
    let up = neri_px::time::uptime_secs();
    let mut y = head(ui, st, b, "cpu", "система", &crate::tf!("работает {} ч {} мин", "up {} h {} min", "em execução há {} h {} min", up / 3600, up / 60 % 60));
    let rows: [(&str, &str, String, &str); 4] = [
        ("cpu", "процессор", format!("{:.0}%", s.cpu * 100.0), "cpu"),
        ("ram", "память", crate::tf!("{:.1} / {:.0} ГБ", "{:.1} / {:.0} GB", "{:.1} / {:.0} GB", s.mem_used, s.mem_total), "ram"),
        ("temp", "температура", format!("{:.0}°C", s.temp), "temp"),
        ("gauge", "видеокарта", if s.gpu_sleep { "сон".into() } else if s.gpu_temp > 0.0 { format!("{:.0}°C  {:.0}%", s.gpu_temp, s.gpu_load * 100.0) } else { "—".into() }, "gpu"),
    ];
    for (icon, label, val, src) in rows {
        // a click on a card opens Neri Monitor on the matching page
        ui.zone(R::new(b.x - 4, y - 2, b.w + 8, 70), Act::SysMon(match src { "cpu" => "cpu", "ram" => "memory", _ => "sensors" }), Cur::Pointer);
        ui.cv.icon(icon, b.x, y + 3, 2, t.red);
        ui.text_in(PX, R::new(b.x + 22, y, 200, 20), label, t.text_dim);
        ui.text_right(PX, R::new(b.x, y, b.w, 20), &val, t.text);
        let (ser, full) = s.series(src);
        let data: Vec<f32> = ser.tail(140).iter().map(|v| v / full).collect();
        let gr = R::new(b.x, y + 24, b.w, 42);
        widgets::graph(ui, gr, &data, "bars", "scroll", st.sys_phase(), if src == "temp" && s.temp > 80.0 { t.ember } else { t.red }, None);
        y += 74;
    }
    ui.text_in(PX, R::new(b.x, y, 140, 20), "диск /", t.text_dim);
    ui.cv.gauge(R::new(b.x + 90, y + 4, b.w - 150, 12), 24, s.disk, t.red, t.surface.lerp(t.border, 0.3), 2);
    ui.text_right(PX, R::new(b.x, y, b.w, 20), &format!("{:.0}%", s.disk * 100.0), t.text);
    ui.button(R::new(b.x, b.bottom() - 28, b.w, 28), "процессы", "cpu", Tone::Plain, false, true, Act::SysMon("processes"));
}

impl App {
    pub fn popup_key(&mut self, e: &KeyEvent) {
        if self.st.popup_is("start") && self.start_key(e) {
            return;
        }
        if self.st.field_focus == Some("wifi") {
            match e.keysym {
                Keysym::Escape => {
                    self.st.field_focus = None;
                    self.st.wifi_target.clear();
                    self.resize_popup();
                }
                Keysym::Return | Keysym::KP_Enter => {
                    let ssid = self.st.wifi_target.clone();
                    self.wifi_connect(&ssid);
                }
                _ => {
                    let mods = self.mods;
                    self.st.wifi_pass.secret = true;
                    App::edit_field(&mut self.st.wifi_pass, e, &mods);
                }
            }
            self.dirty(&SKind::Popup);
            return;
        }
        if self.st.popup.as_ref().is_some_and(|p| matches!(p.kind, "cal" | "notifs")) && self.st.field_focus.is_none() && self.notif_centre_key(e) {
            return;
        }
        if self.st.field_focus == Some("notifq") {
            match e.keysym {
                Keysym::Escape => {
                    // сперва поиск: очистить и уйти из поля; потом уже закрывается всплывашка
                    self.st.field_focus = None;
                    self.st.notif_q.clear();
                }
                Keysym::Return | Keysym::KP_Enter => self.st.field_focus = None,
                _ => {
                    let mods = self.mods;
                    App::edit_field(&mut self.st.notif_q, e, &mods);
                }
            }
            self.dirty(&SKind::Popup);
            self.resize_popup();
            return;
        }
        if e.keysym == Keysym::Escape {
            self.close_popup();
        }
    }

    /// щелчок по сети. Подключённая — отключить; новая с паролем — сначала поле; иначе пробуем,
    /// а если NetworkManager попросит пароль (не сохранён, лежал в KWallet живой сессии, сменили),
    /// поток вернёт `ask` и поле откроется само (app.rs, Msg::Net)
    pub fn wifi_connect(&mut self, ssid: &str) {
        if self.st.net.busy {
            return;
        }
        let Some(n) = self.st.net.nets.iter().find(|n| n.ssid == ssid).cloned() else { return };
        if n.active {
            let by = if n.uuid.is_empty() { ["id".to_string(), n.ssid.clone()] } else { ["uuid".to_string(), n.uuid.clone()] };
            crate::net::wifi_cmd(vec!["connection".into(), "down".into(), by[0].clone(), by[1].clone()], self.tx.clone(), self.st.net.clone());
            return;
        }
        let typed = self.st.wifi_target == ssid && !self.st.wifi_pass.text.is_empty();
        if !n.known && n.secure && !typed && !n.sec.contains("802.1X") {
            self.st.wifi_target = ssid.to_string();
            self.st.wifi_pass.clear();
            self.st.field_focus = Some("wifi");
            self.resize_popup();
            self.dirty(&SKind::Popup);
            return;
        }
        let pass = typed.then(|| std::mem::take(&mut self.st.wifi_pass.text));
        self.st.wifi_target.clear();
        self.st.wifi_pass.clear();
        self.st.field_focus = None;
        crate::net::wifi_connect(n, pass, self.tx.clone(), self.st.net.clone());
        self.resize_popup();
    }
}

fn switch(ui: &mut Ui, st: &State, r: R, label: &str, on: bool, act: Act) {
    if crate::popkit::on(st) {
        crate::popkit::switch(ui, st, r, label, on, act);
    } else {
        ui.toggle(r, label, "", on, act);
    }
}

/// a Wi-Fi network as a card row: four signal bars in the holder, the name, a lock, the strength
fn wifi_row(ui: &mut Ui, st: &State, r: R, n: &crate::net::WifiNet) {
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    let on = n.active;
    let hov = !st.net.busy && ui.hover(r);
    let rad = t.radii.md.min(r.h / 2);
    crate::popkit::fill(ui, r, rad, if on { t.tile_on_fill } else if hov { t.glass.card_hover } else { t.glass.card });
    crate::popkit::ring(ui, r, rad, if on { t.tile_on_border } else if hov { t.border.glass_hover } else { t.border.soft });
    // four bars, 3 px wide, 2 px apart, bottoms on one line, the whole group centred in a 22 px cell
    let cell = R::new(r.x + 6, r.y, 22, r.h);
    let gw = 4 * 3 + 3 * 2;
    let gx = cell.x + neri_px::vicon::centre(cell.w, gw);
    let base = r.y + neri_px::vicon::centre(r.h, 12) + 12;
    for k in 0..4 {
        let h = 3 + k * 3;
        let lit = n.signal as i32 > k * 25;
        crate::popkit::fill(ui, R::new(gx + k * 5, base - h, 3, h), 1, if lit { c.accent } else { t.border.glass });
    }
    let sig = format!("{}", n.signal);
    let sw = ui.w(PX, &sig);
    ui.text_right(PX, R::new(r.x, r.y, r.w - 10, r.h), &sig, t.roles.text_sub);
    let mut right = r.right() - 10 - sw - 8;
    if n.secure {
        let ic = R::new(right - 20, r.y, 20, r.h);
        crate::popkit::icon_in(ui, "lock", ic, neri_px::tokens::size::GLYPH, if on { crate::popkit::safe(ui, st, c.accent) } else { t.roles.text_sub });
        right = ic.x - 6;
    }
    ui.text_in(PX, R::new(r.x + 34, r.y, (right - r.x - 34).max(0), r.h), &n.ssid, if on { crate::popkit::safe(ui, st, c.accent) } else { c.text });
    ui.zone(r, Act::WifiNet(n.ssid.clone()), Cur::Pointer);
}

/// the Orbits | List switch at the right of a header, and whether the orbit view is on for this popup
fn orbit_view(ui: &mut Ui, st: &State, b: R, have: bool) -> bool {
    if !crate::popkit::on(st) || !have {
        return false;
    }
    let w = 140;
    crate::popkit::segmented(ui, st, R::new(b.right() - w, b.y, w, 28), ["орбиты", "список"], if st.pop_orbits { 0 } else { 1 }, [Act::PopView(true), Act::PopView(false)]);
    st.pop_orbits
}

/// the height of the field of the orbit view
pub(crate) const ORBIT_H: i32 = 330;

/// a labelled slider: the 6 px track of the Orbit look, or the segmented gauge of the others
pub(crate) fn slide(ui: &mut Ui, st: &State, r: R, label: &str, v: f32, vtext: &str, act: Act) {
    if crate::popkit::on(st) {
        crate::popkit::slider(ui, st, r, label, v, vtext, act);
    } else {
        ui.slider(r, label, v, vtext, 20, act);
    }
}
