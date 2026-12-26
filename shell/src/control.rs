// Панель управления (из neri-lite): ПКМ по пустому месту бара или `neri msg control`. Слева — часы и
// дата на обоях под вуалью, время работы системы (щелчок — выбор обоев); справа — два вертикальных
// ползунка клетками: громкость и яркость (подсветка ноутбука, bright.rs; без неё ползунок погашен).
// Под ними — что играет (если играет), плитки на выбор (controlTiles, до MAX штук): каждая — уже
// существующее действие шелла (Wi-Fi, bluetooth, не беспокоить, ночной свет…), своё здесь только
// рисование. Внизу — бар: его край одним щелчком и «настроить» (настройки → бар → вид).

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY_FULL, RU_MON};
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
use neri_px::tokens;

/// плитки: ключ, подпись (подсказка при наведении), значок
pub const TILES: &[(&str, &str, &str)] = &[
    ("wifi", "Wi-Fi", "wifi"),
    ("bt", "Bluetooth", "bt"),
    ("dnd", "не беспокоить", "bellx"),
    ("night", "ночной свет", "moon"),
    ("caffeine", "кофе", "coffee"),
    ("mic", "микрофон", "mic"),
    ("mute", "звук", "speaker"),
    ("profile", "профиль питания", "gauge"),
    ("theme", "светлая тема", "sun"),
    ("curtain", "шторка", "eye"),
    ("edit", "правка стола", "drag"),
    ("settings", "настройки", "gear"),
    ("lock", "заблокировать", "lock"),
    ("power", "питание", "power"),
];
/// плиток в ряду — сколько квадратов влезает
pub const MAX: usize = 6;
/// высота часов с ползунками, строки музыки и строки бара внизу
const TOP_H: i32 = 150;
const MEDIA_H: i32 = 46;
const FOOT_H: i32 = 26;

/// размер всплывашки: строка музыки — только пока что-то играет или стоит на паузе
pub fn size(st: &State) -> (i32, i32) {
    if crate::popkit::on(st) {
        return orbit_size(st);
    }
    let media = if st.media.title.is_empty() { 0 } else { MEDIA_H + 10 };
    (480, 6 + 24 + TOP_H + 12 + media + 66 + 14 + FOOT_H + 2)
}

/// плитка горит
pub(crate) fn lit(st: &State, k: &str) -> bool {
    match k {
        "wifi" => st.net.wifi_present && st.net.wifi_on,
        "bt" => st.bt.powered,
        "dnd" => crate::notif::dnd_on(&st.set),
        "night" => st.night.on,
        "caffeine" => st.caffeine.on,
        "mic" => !st.audio.mic_muted,
        "mute" => !st.audio.muted,
        "theme" => st.set.light,
        "curtain" => st.curtain.is_some(),
        "edit" => st.editing,
        // горит, когда профиль не обычный (экономия или производительность)
        "profile" => st.prof.present && st.prof.active != "balanced",
        _ => false,
    }
}

/// плитки с состоянием (горит / не горит): только у них есть «ждём» и «не вышло»
pub(crate) fn stateful(k: &str) -> bool {
    matches!(k, "wifi" | "bt" | "dnd" | "night" | "caffeine" | "mic" | "mute" | "theme" | "curtain" | "profile")
}

/// вкладка настроек плитки (правый щелчок); None — своей вкладки нет
pub(crate) fn settings_of(k: &str) -> Option<&'static str> {
    Some(match k {
        "bt" => "bt",
        "dnd" => "notif",
        "night" => "comfort",
        "caffeine" | "profile" | "power" | "lock" => "power",
        "theme" => "color",
        "curtain" => "look",
        "edit" => "widgets",
        _ => return None,
    })
}

/// сколько ждать, пока плитка станет какой надо, и сколько потом показывать, что не вышло
pub(crate) const WAIT: std::time::Duration = std::time::Duration::from_secs(4);
pub(crate) const FAIL_SHOWN: std::time::Duration = std::time::Duration::from_secs(9);

/// состояние нажатой плитки: None — обычное; Some(false) — ждём; Some(true) — не вышло
pub(crate) fn pending_state(lit_now: bool, want: bool, since: std::time::Duration) -> Option<bool> {
    if lit_now == want || since >= FAIL_SHOWN {
        None
    } else {
        Some(since >= WAIT)
    }
}

/// что делает плитка: действие шелла, которое уже есть у его панелей
pub(crate) fn act_of(st: &State, k: &str) -> Act {
    match k {
        "wifi" => Act::Wifi(!st.net.wifi_on),
        "bt" => Act::BtPower(!st.bt.powered),
        "dnd" => Act::Dnd,
        "night" => Act::NightToggle,
        "caffeine" => Act::CaffeineToggle,
        "mic" => Act::MicMute,
        "mute" => Act::VolMute,
        "theme" => Act::SCycle(if st.set.light { "theme_dark" } else { "theme_light" }),
        "curtain" => Act::Curtain,
        "profile" => Act::SCycle("prof_next"),
        "edit" => Act::EditStart,
        "settings" => Act::Settings,
        "lock" => Act::LockNow,
        "power" => Act::Power,
        _ => Act::Block,
    }
}

/// значок по состоянию: колокольчик и звук — перечёркнуты
pub(crate) fn icon_of(st: &State, k: &str, icon: &'static str) -> &'static str {
    match k {
        "dnd" if !crate::notif::dnd_on(&st.set) => "bell",
        "mute" if st.audio.muted => "mute",
        "profile" if st.prof.present => st.prof.icon(),
        _ => icon,
    }
}

/// время работы системы из /proc/uptime (читается при отрисовке панели — она открыта недолго)
fn uptime() -> String {
    let s = neri_px::time::uptime_secs();
    let (d, h, m) = (s / 86400, s / 3600 % 24, s / 60 % 60);
    if d > 0 {
        crate::tf!("работает {} д {} ч {} мин", "up {} d {} h {} min", "ligado há {} d {} h {} min", d, h, m)
    } else {
        crate::tf!("работает {} ч {} мин", "up {} h {} min", "ligado há {} h {} min", h, m)
    }
}

/// вертикальный ползунок: клетки снизу вверх, значок и процент под ними; off — погашен
fn vslider(ui: &mut Ui, r: R, icon: &str, v: f32, off: bool, act: Act) {
    let t = ui.t;
    let hov = act != Act::Block && ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(t.surface, if hov { t.red } else { t.border }));
    let track = R::new(r.x + 12, r.y + 10, r.w - 24, r.h - 62);
    let cells = 12;
    let ch = (track.h - (cells - 1) * 2) / cells;
    let on = if off { 0 } else { (v.clamp(0.0, 1.0) * cells as f32).round() as i32 };
    for i in 0..cells {
        let y = track.y + track.h - (i + 1) * ch - i * 2;
        ui.cv.fill(R::new(track.x, y, track.w, ch), if i < on { t.red } else { t.surface_hi.lerp(t.border, 0.45) });
    }
    ui.cv.icon(icon, r.x + r.w / 2 - 7, r.bottom() - 46, 2, if off { t.text_faint } else { t.red });
    let pct = if off { "—".to_string() } else { format!("{}%", (v * 100.0).round()) };
    ui.text_center(PX, R::new(r.x, r.bottom() - 26, r.w, 20), &pct, if off { t.text_faint } else { t.text });
    // без звука ползунок тянуть можно; без подсветки (Act::Block) — нечего
    if act != Act::Block {
        ui.zone(R::new(r.x, track.y - 4, r.w, track.h + 8), act, Cur::Pointer);
    }
}

pub fn draw(ui: &mut Ui, st: &State, b: R) {
    if crate::popkit::on(st) {
        return orbit_draw(ui, st, b);
    }
    let t = ui.t;
    const GAP: i32 = 10;
    let side = (b.w - (MAX as i32 - 1) * GAP) / MAX as i32;
    let top_h = TOP_H;
    let sw = 60;
    // часы на обоях: щелчок — выбор обоев
    let card = R::new(b.x, b.y, b.w - 2 * sw - GAP - 12, top_h);
    ui.cv.pxbox(card, &BoxStyle::new(t.code_bg, t.border));
    let inner = card.inset(2);
    ui.cv.push_clip(inner);
    if let Some(img) = &st.wall {
        let k = (inner.w as f32 / img.w.max(1) as f32).max(inner.h as f32 / img.h.max(1) as f32);
        let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
        ui.cv.image_scaled(img, R::new(inner.x + (inner.w - dw) / 2, inner.y + (inner.h - dh) / 2, dw, dh), 1.0);
    }
    ui.cv.fill(inner, neri_px::face::veil(&t, Some(0.45)));
    ui.cv.pop_clip();
    if ui.hover(card) {
        ui.cv.icon("image", card.right() - 26, card.y + 10, 2, t.text);
    }
    ui.zone(card, Act::SWall("browse"), Cur::Pointer);
    let tm = local_now();
    let face = font::px(48);
    let time = crate::clock::clock_text(&tm, st.set.clock_seconds);
    let (lx, ty) = (card.x + 16, card.y + 14);
    ui.text(face, lx, ty, &time, t.text_hi);
    let date = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
    let ly = ty + ui.f.line(face) + 4;
    ui.cv.text_in(ui.f, PX, R::new(lx, ly, card.w - 32, 18), &date, t.text);
    // низ карточки: время работы, а под мышью на плитке — её название (у плиток одни значки)
    let tiles: Vec<&(&str, &str, &str)> = st.set.control_tiles.iter().filter_map(|k| TILES.iter().find(|x| x.0 == k)).take(MAX).collect();
    let n = tiles.len() as i32;
    let mut y = b.y + top_h + 12;
    // что играет: обложка, трек, три кнопки
    if !st.media.title.is_empty() {
        media_row(ui, st, R::new(b.x, y, b.w, MEDIA_H));
        y += MEDIA_H + 10;
    }
    let x0 = b.x + (b.w - n * side - (n - 1).max(0) * GAP) / 2;
    let tile_y = y;
    let at = |i: usize| R::new(x0 + i as i32 * (side + GAP), tile_y, side, side);
    // нажатая плитка не стала какой надо: строка внизу карточки говорит об этом, пока видна ошибка
    let failed = st.tile_pending.and_then(|(k, want, at0)| (pending_state(lit(st, k), want, at0.elapsed()) == Some(true)).then_some(k));
    match (0..tiles.len()).find(|i| ui.hover(at(*i))) {
        _ if failed.is_some() => {
            let name = TILES.iter().find(|x| Some(x.0) == failed).map(|x| crate::i18n::tr(x.1)).unwrap_or_default();
            let msg = crate::tf!("{} не отвечает — правый щелчок по плитке: настройки", "{} did not respond — right-click the tile for its settings", "{} não respondeu — clique direito no bloco: ajustes", name);
            // две строки: на одной длинные языки не помещаются
            ui.wrap(PX, R::new(lx, card.bottom() - 44, card.w - 32, 36), &msg, t.warn, 2)
        }
        Some(i) => ui.text_in(PX, R::new(lx, card.bottom() - 30, card.w - 32, 18), tiles[i].1, t.text),
        None => ui.cv.text_in(ui.f, PX, R::new(lx, card.bottom() - 30, card.w - 32, 18), &uptime(), t.text_dim.lerp(t.text, 0.5)),
    };
    // ползунки во всю высоту часов
    let sx = card.right() + 12;
    let a = &st.audio;
    vslider(ui, R::new(sx, b.y, sw, top_h), if a.muted { "mute" } else { "speaker" }, a.volume as f32, a.muted, Act::CtlVol);
    vslider(ui, R::new(sx + sw + GAP, b.y, sw, top_h), "sun", st.bright.unwrap_or(0.0), st.bright.is_none(), if st.bright.is_some() { Act::CtlBright } else { Act::Block });
    // плитки: квадраты по центру ряда, одни значки
    for (i, (k, _, icon)) in tiles.into_iter().enumerate() {
        let rr = at(i);
        let on = lit(st, k);
        let hov = ui.hover(rr);
        // ждём (рамка мигает) или не вышло (рамка цвета предупреждения) — только у только что нажатой плитки
        let pend = st.tile_pending.filter(|p| p.0 == *k).and_then(|(_, want, at0)| pending_state(on, want, at0.elapsed()));
        let edge = match pend {
            // ждём: рамка мигает; при «меньше движения» (и без анимаций) — ровная, цвета свечения
            Some(false) if !st.set.anim() => t.ember,
            Some(false) => {
                ui.anim = true;
                if ui.blink { t.ember } else { t.border }
            }
            Some(true) => t.warn,
            None if on => t.ember,
            None if hov => t.red,
            None => t.border,
        };
        ui.cv.pxbox(rr, &BoxStyle::new(if on { t.red } else if hov { t.surface_hi } else { t.surface }, edge).bevel(true));
        ui.cv.icon(icon_of(st, k, icon), rr.x + (rr.w - 28) / 2, rr.y + (rr.h - 28) / 2, 4, if on { t.on_accent } else { t.text });
        ui.zone(rr, Act::Tile(k), Cur::Pointer);
    }
    y += side + 14;
    bar_row(ui, st, R::new(b.x, y, b.w, FOOT_H));
}

// ── the Control Center of the Orbit look (video: 472 wide, 2 x N tiles of 58, volume and brightness rows, tab bar) ─────────────────────────

const O_W: i32 = 480;
const O_HERO: i32 = 72;
const O_TILE_H: i32 = tokens::size::TILE_H;
const O_GAP: i32 = tokens::GAP_ROW;
const O_ROW: i32 = 32;
const O_TABS: i32 = 52;
/// the bar-position row of the Orbit control panel: round 32 px buttons around 16 px glyphs
const O_FOOT: i32 = 32;
/// the settings row
const O_SET: i32 = tokens::size::ROW_H;

pub(crate) fn tiles_of(st: &State) -> Vec<&'static (&'static str, &'static str, &'static str)> {
    st.set.control_tiles.iter().filter_map(|k| TILES.iter().find(|x| x.0 == k)).take(MAX).collect()
}

fn orbit_size(st: &State) -> (i32, i32) {
    let rows = (tiles_of(st).len() as i32 + 1) / 2;
    let media = if st.media.title.is_empty() { 0 } else { MEDIA_H + O_GAP };
    let tiles = if rows > 0 { rows * O_TILE_H + (rows - 1) * O_GAP + O_GAP } else { 0 };
    // the body: caption, hero, media, tiles, two slider rows, the bar row, the tab bar (each block separated by one gap)
    let body = 22 + O_HERO + O_GAP + media + tiles + 2 * O_ROW + 6 + O_GAP + O_SET + O_GAP + O_GAP + O_FOOT + O_GAP + O_TABS;
    (O_W, 6 + 24 + body)
}

/// the subtitle of a tile: on or off (the pending and failed states say so in the hero line)
pub(crate) fn tile_sub(st: &State, k: &str, on: bool) -> String {
    match k {
        "profile" if st.prof.present => st.prof.active.clone(),
        "wifi" if on => st.net.active.iter().find(|a| a.1 == "wifi").map(|a| a.0.clone()).unwrap_or_else(|| crate::i18n::tr("вкл").to_string()),
        "bt" if on => {
            let n = st.bt.devices.iter().filter(|d| d.connected).count();
            if n > 0 { crate::tf!("подключено {n}", "{n} connected", "{n} conectados") } else { crate::i18n::tr("вкл").to_string() }
        }
        "settings" | "lock" | "power" | "edit" => String::new(),
        _ => crate::i18n::tr(if on { "вкл" } else { "выкл" }).to_string(),
    }
}

/// a horizontal slider row: a 30 px icon button, the 6 px track, the percentage. The drag zone is exactly the track
pub(crate) fn hslider(ui: &mut Ui, st: &State, r: R, icon: &str, (v, off): (f32, bool), press: Act, drag: Act) {
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    let btn = R::new(r.x, r.y, O_ROW, O_ROW);
    let hov = press != Act::Block && ui.hover(btn);
    crate::popkit::fill(ui, btn, 10, if hov { t.glass.card_hover } else { t.glass.card });
    crate::popkit::icon_in(ui, icon, btn, tokens::size::ICON, if off { t.roles.text_sub } else { c.accent });
    if press != Act::Block {
        ui.zone(btn, press, Cur::Pointer);
    }
    let pct = if off { "—".to_string() } else { format!("{}%", (v * 100.0).round() as i32) };
    let pw = 44;
    let row = R::new(btn.right() + 10, r.y, r.w - O_ROW - 10 - pw - 6, O_ROW);
    let tr = crate::popkit::track(row);
    let hot = drag != Act::Block && ui.hover(R::new(tr.x, row.y, tr.w, row.h));
    crate::popkit::bar(ui, &t, tr, if off { 0.0 } else { v }, hot && !off);
    ui.text_right(PX, R::new(r.right() - pw, r.y, pw, O_ROW), &pct, if off { t.roles.text_sub } else { c.text });
    if drag != Act::Block {
        ui.zone(R::new(tr.x, row.y, tr.w, row.h), drag, Cur::Pointer);
    }
}

fn orbit_draw(ui: &mut Ui, st: &State, b: R) {
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    // caption and the uptime
    ui.text_in(font::px(14), R::new(b.x, b.y, b.w, 20), &crate::i18n::tr("центр управления").to_uppercase(), t.roles.text_sub);
    ui.text_right(PX, R::new(b.x, b.y, b.w, 18), &uptime(), t.roles.text_sub);
    let mut y = b.y + 22;
    // hero: the time and the date over the wallpaper; a click opens the wallpaper picker
    let hero = R::new(b.x, y, b.w, O_HERO);
    let rad = t.radii.lg;
    ui.cv.style.radius = rad.clamp(0, 255) as u8;
    ui.cv.pxbox(hero, &BoxStyle::new(t.glass.card, t.border.soft));
    // the picture and its veil are clipped to the plate's own rounded edge (one pixel in), not to a square that pokes out of the corners
    let inner = hero.inset(1);
    let veil = neri_px::face::veil(&ui.t, Some(0.55));
    // the picture ends in the same arc as the plate under it (a square picture corner stuck out of the round card)
    ui.cv.round_photo(inner, (rad - 1).min(inner.h / 2), |cv| {
        cv.push_clip(inner);
        if let Some(img) = &st.wall {
            let k = (inner.w as f32 / img.w.max(1) as f32).max(inner.h as f32 / img.h.max(1) as f32);
            let (dw, dh) = ((img.w as f32 * k).ceil() as i32, (img.h as f32 * k).ceil() as i32);
            cv.image_scaled(img, R::new(inner.x + (inner.w - dw) / 2, inner.y + (inner.h - dh) / 2, dw, dh), 1.0);
        }
        cv.fill(inner, veil);
        cv.pop_clip();
    });
    ui.zone(hero, Act::SWall("browse"), Cur::Pointer);
    let tm = local_now();
    let face = font::px(40);
    let time = crate::clock::clock_text(&tm, st.set.clock_seconds);
    let lh = ui.f.line(face);
    ui.text(face, hero.x + 16, hero.y + neri_px::vicon::centre(hero.h, lh), &time, c.text);
    let date = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
    // the name of the pressed tile under the pointer, or the date
    let tiles = tiles_of(st);
    let n = tiles.len() as i32;
    let failed = st.tile_pending.and_then(|(k, want, at0)| (pending_state(lit(st, k), want, at0.elapsed()) == Some(true)).then_some(k));
    let cells: Vec<R> = {
        let rows = (n + 1) / 2;
        let media = if st.media.title.is_empty() { 0 } else { MEDIA_H + O_GAP };
        let ty = hero.bottom() + O_GAP + media;
        let mut v = vec![];
        for rw in 0..rows {
            let cs = crate::popkit::cells(b.x, ty + rw * (O_TILE_H + O_GAP), b.w, O_TILE_H, 2, O_GAP);
            v.extend(cs.into_iter().take((n - rw * 2).min(2) as usize));
        }
        v
    };
    let hov_tile = (0..tiles.len()).find(|i| ui.hover(cells[*i]));
    let tx = hero.right() - 16;
    let line = match (failed, hov_tile) {
        (Some(k), _) => {
            let name = TILES.iter().find(|x| x.0 == k).map(|x| crate::i18n::tr(x.1)).unwrap_or_default();
            crate::tf!("{} не отвечает — правый щелчок: настройки", "{} did not respond: right-click for its settings", "{} não respondeu: clique direito para ajustes", name)
        }
        (None, Some(i)) => crate::i18n::tr(tiles[i].1).to_string(),
        _ => date,
    };
    let lw = (tx - (hero.x + 16 + ui.w(face, &time)) - 16).max(0);
    let warn = failed.is_some();
    let dl = R::new(hero.right() - 16 - lw, hero.y, lw, hero.h);
    ui.wrap(PX, R::new(dl.x, dl.y + neri_px::vicon::centre(hero.h, 34), dl.w, 36), &line, if warn { c.warning } else { c.text_sub }, 2);
    y = hero.bottom() + O_GAP;
    // what is playing
    if !st.media.title.is_empty() {
        orbit_media(ui, st, R::new(b.x, y, b.w, MEDIA_H));
        y += MEDIA_H + O_GAP;
    }
    // the tiles: two columns, 58 high, 8 apart
    for (i, (k, name, icon)) in tiles.iter().enumerate() {
        let rr = cells[i];
        let on = lit(st, k);
        let pend = st.tile_pending.filter(|p| p.0 == *k).and_then(|(_, want, at0)| pending_state(on, want, at0.elapsed()));
        let edge = match pend {
            Some(false) if !st.set.anim() => Some(c.accent),
            Some(false) => {
                ui.anim = true;
                Some(if ui.blink { c.accent } else { t.border.soft })
            }
            Some(true) => Some(c.warning),
            None => None,
        };
        crate::popkit::tile(ui, st, rr, icon_of(st, k, icon), crate::i18n::tr(name), &tile_sub(st, k, on), on, edge, Act::Tile(k));
    }
    let rows = (n + 1) / 2;
    if rows > 0 {
        y += rows * O_TILE_H + (rows - 1) * O_GAP + O_GAP;
    }
    // volume and brightness
    let a = &st.audio;
    hslider(ui, st, R::new(b.x, y, b.w, O_ROW), if a.muted { "mute" } else { "speaker" }, (a.volume.min(1.0) as f32, a.muted), Act::VolMute, Act::VolSlider);
    y += O_ROW + 6;
    hslider(ui, st, R::new(b.x, y, b.w, O_ROW), "sun", (st.bright.unwrap_or(0.0), st.bright.is_none()), Act::Block, if st.bright.is_some() { Act::CtlBrightH } else { Act::Block });
    y += O_ROW + O_GAP;
    crate::popkit::row(ui, st, R::new(b.x, y, b.w, O_SET), "gear", crate::i18n::tr("настройки"), "", false, true, Act::Settings);
    crate::popkit::icon_in(ui, "right", R::new(b.right() - 32, y, 24, O_SET), tokens::size::GLYPH, t.roles.text_sub);
    y += O_SET + O_GAP;
    orbit_bar_row(ui, st, R::new(b.x, y, b.w, O_FOOT));
    y += O_FOOT + O_GAP;
    orbit_tabs(ui, st, R::new(b.x, y, b.w, O_TABS));
}

/// the media line: cover, track, artist and three round buttons
fn orbit_media(ui: &mut Ui, st: &State, r: R) {
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    let m = &st.media;
    crate::popkit::card(ui, st, r, false);
    let a = R::new(r.x + 5, r.y + 5, r.h - 10, r.h - 10);
    match st.art.get(&m.art).cloned().flatten() {
        Some(img) => {
            ui.cv.style.radius = 8;
            ui.cv.image_rrect(&img, a, 8, 1.0);
        }
        None => {
            crate::popkit::fill(ui, a, 8, c.surface);
            crate::popkit::icon_in(ui, "music", a, 14, c.text_sub);
        }
    }
    let bw = 28;
    let tx = a.right() + 10;
    let tw = r.right() - tx - 3 * (bw + 4) - 10;
    let text = R::new(tx, r.y + 4, tw, r.h - 8);
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 5, tw, 18), &m.title, c.text);
    let sub = if m.artist.is_empty() { crate::i18n::tr(if m.playing() { "играет" } else { "пауза" }).to_string() } else { m.artist.clone() };
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 23, tw, 18), &sub, t.roles.text_sub);
    ui.zone(text, Act::Popup("media"), Cur::Pointer);
    let mut bx = r.right() - 3 * (bw + 4) - 2;
    for (icon, act) in [("prev", Act::MediaPrev), (if m.playing() { "pause" } else { "play" }, Act::MediaPlay), ("next", Act::MediaNext)] {
        let br = R::new(bx, r.y + neri_px::vicon::centre(r.h, bw), bw, bw);
        let main = matches!(act, Act::MediaPlay);
        let h = ui.hover(br);
        crate::popkit::fill(ui, br, bw / 2, if main { c.accent } else if h { t.glass.card_hover } else { t.glass.card });
        crate::popkit::icon_in(ui, icon, br, 14, if main { t.on_accent } else { c.text });
        ui.zone(br, act, Cur::Pointer);
        bx += bw + 4;
    }
}

/// the bar row: the four edges as round buttons, "bar settings" at the right
fn orbit_bar_row(ui: &mut Ui, st: &State, r: R) {
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    let lw = ui.w(PX, "бар") + 10;
    ui.text_in(PX, R::new(r.x, r.y, lw, r.h), "бар", t.roles.text_sub);
    let mut x = r.x + lw;
    for ((k, name), icon) in crate::bar::EDGES.iter().zip(["up", "down", "left", "right"]) {
        let br = R::new(x, r.y, r.h, r.h);
        let on = st.set.bar_pos == *k;
        let h = ui.hover(br);
        crate::popkit::fill(ui, br, r.h / 2, if on { t.tile_on_fill } else if h { t.glass.card_hover } else { t.glass.card });
        crate::popkit::ring(ui, br, r.h / 2, if on { t.tile_on_border } else { t.border.soft });
        crate::popkit::icon_in(ui, icon, br, tokens::size::GLYPH, if on { c.accent } else { c.text });
        ui.zone(br, if on { Act::Block } else { Act::SPlace("bar_pos", k) }, Cur::Pointer);
        if h {
            ui.text_in(PX, R::new(r.x + lw + 4 * (r.h + 4) + 4, r.y, 120, r.h), name, t.roles.text_sub);
        }
        x += r.h + 4;
    }
    let label = "настроить бар";
    let bw = ui.w(PX, label) + 44;
    ui.button(R::new(r.right() - bw, r.y, bw, r.h), label, "gear", Tone::Ghost, false, true, Act::OpenTab("bar"));
}

/// the bottom tab bar: Home (here), Calendar, Monitoring, Power: the other three open the popups that already hold those pages
fn orbit_tabs(ui: &mut Ui, st: &State, r: R) {
    let t = crate::popkit::tokens(ui, &st.set);
    let c = t.roles;
    crate::popkit::fill(ui, r, t.radii.lg.min(r.h / 2), t.glass.card);
    crate::popkit::ring(ui, r, t.radii.lg.min(r.h / 2), t.border.soft);
    let inner = r.inset(4);
    let tabs = [("home", "главная", Act::Block), ("calendar", "календарь", Act::Popup("cal")), ("cpu", "мониторинг", Act::Popup("sys")), ("power", "питание", Act::Popup("profile"))];
    for (i, cell) in crate::popkit::cells(inner.x, inner.y, inner.w, inner.h, 4, 4).into_iter().enumerate() {
        let (icon, label, act) = tabs[i].clone();
        let on = i == 0;
        let hov = !on && ui.hover(cell);
        let rad = t.radii.md.min(cell.h / 2);
        if on {
            crate::popkit::fill(ui, cell, rad, t.tile_on_fill);
        } else if hov {
            crate::popkit::fill(ui, cell, rad, t.glass.card_hover);
        }
        // the icon and the label as one block, centred in the cell
        let ink = if on { crate::popkit::safe(ui, st, c.accent) } else { c.text_sub };
        let (ih, gap, lh) = (tokens::size::GLYPH, 4, 18);
        let top = cell.y + neri_px::vicon::centre(cell.h, ih + gap + lh);
        crate::popkit::icon_in(ui, icon, R::new(cell.x, top, cell.w, ih), ih, ink);
        let l = crate::i18n::tr(label);
        ui.text_center(font::px(14), R::new(cell.x, top + ih + gap, cell.w, lh), l, ink);
        if !on {
            ui.zone(cell, act, Cur::Pointer);
        }
    }
}

/// строка музыки: обложка (или эквалайзер), исполнитель и трек, назад · играть · дальше
fn media_row(ui: &mut Ui, st: &State, r: R) {
    let t = ui.t;
    let m = &st.media;
    ui.cv.pxbox(r, &BoxStyle::new(t.surface, t.border));
    let a = R::new(r.x + 4, r.y + 4, r.h - 8, r.h - 8);
    match st.art.get(&m.art).cloned().flatten() {
        Some(img) => {
            ui.cv.image_scaled(&img, a, 1.0);
            ui.cv.outline(a, t.border, 1);
        }
        None => {
            ui.cv.fill(a, t.code_bg);
            for i in 0..5 {
                let v = st.viz.get(i * 4 + 2).copied().unwrap_or(0.0);
                let hh = if m.playing() { (3.0 + v * 22.0).round() as i32 } else { 3 };
                ui.cv.fill(R::new(a.x + 6 + i as i32 * 5, a.bottom() - 6 - hh, 3, hh), t.red);
            }
        }
    }
    let bw = 26;
    let tx = a.right() + 10;
    let tw = r.right() - tx - 3 * (bw + 4) - 8;
    let text = R::new(tx, r.y + 4, tw, r.h - 8);
    let hov = ui.hover(text);
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 5, tw, 18), &m.title, if hov { t.text_hi } else { t.text });
    let sub = if m.artist.is_empty() { crate::i18n::tr(if m.playing() { "играет" } else { "пауза" }).to_string() } else { m.artist.clone() };
    ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 23, tw, 18), &sub, t.text_dim);
    // щелчок по треку — вся всплывашка музыки
    ui.zone(text, Act::Popup("media"), Cur::Pointer);
    let mut bx = r.right() - 3 * (bw + 4) - 4;
    for (icon, act) in [("prev", Act::MediaPrev), (if m.playing() { "pause" } else { "play" }, Act::MediaPlay), ("next", Act::MediaNext)] {
        let br = R::new(bx, r.y + (r.h - bw) / 2, bw, bw);
        let main = matches!(act, Act::MediaPlay);
        let h = ui.hover(br);
        ui.cv.pxbox(br, &BoxStyle::new(if main { t.red } else if h { t.surface_hi } else { t.panel }, if h { t.ember } else { t.border }).bevel(true));
        ui.cv.icon(icon, br.x + 6, br.y + 6, 2, if main { t.on_accent } else { t.text });
        ui.zone(br, act, Cur::Pointer);
        bx += bw + 4;
    }
}

/// строка бара: край экрана четырьмя стрелками и «настроить» — настройки → бар → вид
fn bar_row(ui: &mut Ui, st: &State, r: R) {
    let t = ui.t;
    ui.cv.fill(R::new(r.x, r.y - 7, r.w, 1), t.border.fade(0.6));
    let lw = ui.w(PX, "бар") + 10;
    ui.text_in(PX, R::new(r.x, r.y, lw, r.h), "бар", t.text_faint);
    let mut x = r.x + lw;
    for ((k, name), icon) in crate::bar::EDGES.iter().zip(["up", "down", "left", "right"]) {
        let br = R::new(x, r.y, 30, r.h);
        let on = st.set.bar_pos == *k;
        let h = ui.hover(br);
        ui.cv.pxbox(br, &BoxStyle::new(if on { t.red } else if h { t.surface_hi } else { t.surface }, if on { t.ember } else if h { t.red } else { t.border }));
        ui.cv.icon(icon, br.x + 8, br.y + (br.h - 14) / 2, 2, if on { t.on_accent } else { t.text });
        ui.zone(br, if on { Act::Block } else { Act::SPlace("bar_pos", k) }, Cur::Pointer);
        if h {
            ui.text_in(PX, R::new(r.x + lw + 4 * 34 + 4, r.y, 120, r.h), name, t.text_dim);
        }
        x += 34;
    }
    let label = "настроить бар";
    let bw = ui.w(PX, label) + 44;
    ui.button(R::new(r.right() - bw, r.y, bw, r.h), label, "gear", Tone::Ghost, false, true, Act::OpenTab("bar"));
}

impl App {
    /// ползунки панели: громкость — системе сразу (pactl), яркость — через logind (bright::set);
    /// на экране — тут же, не дожидаясь их событий
    pub fn control_drag(&mut self, act: &Act, frac: f32) {
        match act {
            Act::CtlVol => {
                self.st.audio.volume = frac as f64;
                crate::audio::set_volume(frac as f64);
            }
            Act::CtlBright => {
                self.st.bright = Some(frac.max(0.01));
                crate::bright::set(frac);
            }
            _ => return,
        }
        self.dirty(&SKind::Popup);
    }

    /// ПКМ по пустому месту бара, `msg control`: открыть панель (открыта — закрыть)
    pub fn toggle_control(&mut self, out: &str, at: (i32, i32)) {
        if self.st.popup_is("control") {
            self.close_popup();
        } else {
            self.open_popup("control", out, at);
        }
    }
}

#[cfg(test)]
mod tile_tests {
    use super::*;
    use std::time::Duration;

    /// Y4: нажали — ждём; стала какой надо — обычная; не стала за WAIT — «не вышло», а после FAIL_SHOWN — снова обычная
    #[test]
    fn a_pressed_tile_waits_then_says_it_failed() {
        assert_eq!(pending_state(false, true, Duration::from_millis(300)), Some(false));
        assert_eq!(pending_state(true, true, Duration::from_millis(300)), None);
        assert_eq!(pending_state(false, true, WAIT), Some(true));
        assert_eq!(pending_state(false, true, FAIL_SHOWN), None);
    }

    #[test]
    fn every_tile_with_a_state_or_a_page_is_covered() {
        for (k, _, _) in TILES {
            assert!(stateful(k) || settings_of(k).is_some() || matches!(*k, "settings" | "wifi" | "mic" | "mute"), "{k}");
        }
        assert!(!stateful("settings") && !stateful("lock"));
    }
}
