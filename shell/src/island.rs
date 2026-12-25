// Остров: часть бара, а не плавающее окно. В середине бара появляется таблетка с тем, что происходит сейчас:
// короткое уведомление одной строкой, громкость и яркость шкалой, раскладка, шторка. Если у уведомления есть
// что показать (картинка, кнопки, длинный текст), под таблеткой на баре висит карточка вплотную (notif.rs), и
// бар с ней читаются одной фигурой. Таблетка раскрывается из середины, звук и яркость идут без анимации.
// Работает при горизонтальном баре. У бара сбоку (Orbit) остров живёт рядом со столбцом: см. `side` и toast.rs.

use crate::app::State;
use crate::font::PX;
use crate::gfx::R;
use crate::notif::{pill, Note};
use crate::ui::{Act, Cur, Ui};

thread_local! {
    /// свободное место бара между левой и правой группами модулей (по последней отрисовке)
    static SPAN: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, i32::MAX)) };
}

pub fn set_span(x0: i32, x1: i32) {
    SPAN.with(|s| s.set((x0, x1)));
}

/// самая узкая таблетка, которую ещё стоит показывать
pub const MIN_PILL: i32 = 150;

/// остров включён, есть где его показать и в баре хватает свободного места: когда открыто много окон и
/// модули занимают весь бар, таблетка не лезет поверх них, уведомления идут карточкой, громкость — обычной плашкой
pub fn on(st: &State) -> bool {
    st.set.island && !crate::bar::vert(&st.set) && !st.bar_hidden && (notch_hosts(st) || fits())
}

/// the island next to a vertical (left or right) rail: a 28..56 px column cannot carry a pill with text, so the pill, the volume capsule and
/// the cards open beside it, flat side on the rail, with fillets where they meet its plate (toast.rs draws them, the Notifs and Osd surfaces
/// are placed by `side_place`). Orbit look only: the older looks keep their own cards at `notifPos`
pub fn side(st: &State) -> bool {
    st.set.island && crate::bar::vert(&st.set) && !st.bar_hidden && crate::orbitkit::on(st)
}

/// something hangs on the bar: the pill on a horizontal bar or the capsule and cards beside a vertical one
pub fn hangs(st: &State) -> bool {
    on(st) || side(st)
}

/// the dynamic notch inside the bar hosts the pill itself: it is narrow while idle and widens when an event comes, so the free span
/// measured on the last (idle) frame says nothing about room. Without this the shell believed there was no pill, drew a separate volume
/// pop-up or notification card, and the pill drew the same thing a moment later: two of everything
fn notch_hosts(st: &State) -> bool {
    crate::bar::embedded(&st.set) && st.set.bar_notch_dynamic
}

pub fn fits() -> bool {
    let (a, b) = SPAN.with(|s| s.get());
    b.saturating_sub(a) >= MIN_PILL
}

/// сколько места под таблетку: середина свободного отрезка бара, ширина не больше него
pub fn span_pill(full: i32, (x0, x1): (i32, i32), bar_w: i32) -> (i32, i32) {
    let free = (x1 - x0).max(0);
    let w = full.min(free);
    let centre = bar_w / 2;
    let x = (centre - w / 2).clamp(x0, (x1 - w).max(x0));
    (x, w)
}

/// где таблетка: на баре — по середине свободного отрезка; внутри выемки — на весь отведённый ей отрезок
pub fn placed(inset: bool, full: i32, span: (i32, i32), bar_w: i32) -> (i32, i32) {
    if inset {
        (span.0, (span.1 - span.0).max(0))
    } else {
        span_pill(full, span, bar_w)
    }
}

/// the opacity of the plate the island text lies on: the notch's own inside the notch, else the bar's (0 in settings: the theme's glass)
pub fn plate_alpha_of(s: &crate::config::Settings, inset: bool, glass: f32) -> f32 {
    let global = if inset && s.bar_notch_alpha > 0.0 {
        Some(s.bar_notch_alpha)
    } else if s.bar_alpha > 0.0 {
        Some(s.bar_alpha)
    } else {
        None
    };
    effective((s.island_alpha > 0.0).then_some(s.island_alpha), global, &s.override_mode).unwrap_or(glass)
}

/// who wins when a surface has its own value and there is a global one (mode `surface`: the own, `global`: the global);
/// None only when neither is set. The shared resolver in overrides.rs replaces this when it lands.
pub fn effective<T: Copy>(surface: Option<T>, global: Option<T>, mode: &str) -> Option<T> {
    if mode == "global" {
        global.or(surface)
    } else {
        surface.or(global)
    }
}

/// does the island use any look of its own (else the plate is exactly what it always was)
fn custom_look(s: &crate::config::Settings) -> bool {
    s.island_style != "plate" || s.island_alpha > 0.0 || s.island_radius >= 0 || s.island_shadow >= 0 || s.island_blur >= 0
}

/// the island's plate: one place for every kind (note, osd, media). `bar_plate`: draw the bar's own plate (float/split bars)
fn paint_plate(ui: &mut Ui, st: &State, r: R, bar_plate: bool, inset: bool, edge: crate::gfx::C) {
    let (s, t) = (&st.set, ui.t);
    if crate::orbitkit::on(st) && !bar_plate {
        return orbit_plate(ui, st, r, inset, edge);
    }
    if !custom_look(s) {
        if bar_plate {
            crate::bar::plate(ui, st, r);
        } else {
            pill(ui, r, r.h / 2, t.surface, edge);
        }
        return;
    }
    let capsule = s.island_style == "capsule";
    let notch = s.island_style == "notch";
    let rad = effective((s.island_radius >= 0).then_some(s.island_radius), Some(if capsule || !notch { r.h / 2 } else { s.radius }), &s.override_mode).unwrap_or(r.h / 2).clamp(0, r.h / 2);
    let global_a = if notch { Some(1.0) } else { None };
    let a = effective((s.island_alpha > 0.0).then_some(s.island_alpha), global_a, &s.override_mode).unwrap_or_else(|| plate_alpha_of(s, inset, t.glass + 0.08).min(1.0));
    let fill = if notch { t.bg } else { t.surface }.alpha(a.clamp(0.0, 1.0));
    if s.island_blur == 1 {
        ui.cv.blur_rect(r, rad);
    }
    let shadow = if s.island_shadow >= 0 { s.island_shadow } else if notch { 40 } else { 0 };
    for k in 0..6 {
        if shadow > 0 {
            ui.cv.fill(R::new(r.x + 4 + k, r.bottom() + k, (r.w - 8 - 2 * k).max(0), 1), crate::gfx::C::hex(0).alpha(0.3 * shadow as f32 / 100.0 * (1.0 - k as f32 / 6.0)));
        }
    }
    let was = ui.cv.style.corners;
    if capsule || notch {
        ui.cv.style.corners = neri_px::style::Corners::Round;
    }
    pill(ui, r, rad, fill, if notch { edge.alpha(0.5) } else { edge });
    ui.cv.style.corners = was;
}

/// the pill on a bar that has no plate of its own (and inside the notch): the card tier of the tokens, a full capsule, the glass border; an
/// urgent message takes the error colour for its border. The island's own radius, opacity, blur and shadow win over the tokens by the
/// shared rule (`overrideMode`); inside the notch the pill sits on the notch's plate and gets no border of its own
fn orbit_plate(ui: &mut Ui, st: &State, r: R, inset: bool, edge: crate::gfx::C) {
    let s = &st.set;
    // inside the notch the body itself widens for the event: it is one continuous shape, so the event gets no second plate (no sticker on a plate)
    if inset {
        return;
    }
    let tk = crate::orbitkit::tok(ui, st);
    let rad = crate::overrides::effective(s.island_radius, -1, crate::overrides::mode_of(s, crate::overrides::Group::Radius));
    let rad = if rad >= 0 { rad } else { r.h / 2 }.min(r.h / 2);
    let alpha = crate::overrides::effective_pct((s.island_alpha * 100.0).round() as i32, 0, crate::overrides::mode_of(s, crate::overrides::Group::Opacity)) as f32 / 100.0;
    let fill = if alpha > 0.0 { tk.glass.card.alpha(alpha) } else { tk.glass.card };
    if s.island_blur == 1 && !inset {
        ui.cv.blur_round(r, rad);
    }
    if s.island_shadow > 0 {
        crate::widgetpanel::soft_shadow(ui, r, rad, ui.t.shade.alpha(1.0), tk.shadow_bar.alpha * s.island_shadow as f32 / 100.0, tk.shadow_bar.blur.min(6), tk.shadow_bar.dy.min(3));
    }
    crate::widgetpanel::round_fill(ui, r, rad, fill);
    if !inset {
        let urgent = edge != ui.t.red && edge != ui.t.border;
        crate::widgetpanel::round_ring(ui, r, rad, 1, if urgent { ui.t.err.alpha(0.85) } else { tk.border.soft.alpha(0.55) });
    }
}

/// which waiting message the pill shows: a critical one beats the others, otherwise the oldest
pub fn top_index(critical: &[bool]) -> usize {
    critical.iter().position(|c| *c).unwrap_or(0)
}

/// the island's motion: the tokens scaled by the global animation speed and the island's own (faster = shorter); off when animations are off
pub fn motion(st: &State) -> neri_px::motion::Motion {
    neri_px::motion::Motion::new(st.set.anim(), st.set.anim_speed.max(0.1) / st.set.island_speed.max(0.25), false)
}

/// the frame of a volume / brightness / track pill fading in (0..1) since it started, 140 ms
fn osd_fade(st: &State) -> f32 {
    let Some((_, at)) = st.osd else { return 1.0 };
    // pictures (NERI_FROZEN_NOW) show the settled pill, not whatever frame the machine reached
    if std::env::var_os("NERI_FROZEN_NOW").is_some() {
        return 1.0;
    }
    let ms = motion(st).fast(neri_px::motion::Group::Popup);
    if ms <= 0.0 {
        return 1.0;
    }
    neri_px::motion::ease_out_cubic((at.elapsed().as_secs_f32() * 1000.0 / ms).min(1.0))
}

/// size of the hover buttons (snooze, close) for a pill of height `ph`
pub fn hover_buttons_size(ph: i32) -> (i32, i32) {
    let bh = (ph - 8).max(16);
    (bh * 2 + 8, bh)
}

/// у уведомления есть что показать кроме строки: картинка, кнопки, длинный или многострочный текст
pub fn rich(n: &Note) -> bool {
    n.image.is_some() || n.actions.iter().any(|a| a.0 != "default") || n.body.contains('\n') || n.body.chars().count() > 70
}

/// что показывает таблетка сейчас
pub enum Pick<'a> {
    /// громкость, яркость, раскладка или шторка
    Osd(&'static str),
    /// уведомление, сколько ещё ждут за ним и как далеко ушло (0 — показывается, 0..1 — уходит: таблетка сжимается и гаснет, а не пропадает разом)
    Note(&'a Note, usize, f32),
    Nothing,
}

/// на баре сейчас таблетка
pub fn shows(st: &State) -> bool {
    on(st) && !matches!(pick(st), Pick::Nothing)
}

pub fn pick(st: &State) -> Pick<'_> {
    if let Some((kind, _)) = st.osd.filter(|(k, _)| *k == "media" || st.set.island_osd) {
        return Pick::Osd(kind);
    }
    let live: Vec<&Note> = st.notifs.popups.iter().filter(|id| st.notifs.leaving_since(**id).is_none()).filter_map(|id| st.notifs.get(*id)).collect();
    if !live.is_empty() {
        let n = live[top_index(&live.iter().map(|n| n.critical).collect::<Vec<_>>())];
        return Pick::Note(n, live.len() - 1, 0.0);
    }
    // последнее уходящее: таблетка доигрывает уход вместе с карточкой
    let gone = st.notifs.popups.iter().find_map(|id| Some((st.notifs.get(*id)?, st.notifs.leaving_since(*id)?)));
    match gone {
        Some((n, at)) => Pick::Note(n, 0, (at.elapsed().as_secs_f32() / st.notifs.leave_s.max(0.01)).clamp(0.01, 1.0)),
        None => Pick::Nothing,
    }
}

thread_local! {
    /// the pointer was on the notification pill the last time it was drawn (read by `App::pill_tick`: hover drops the card)
    static PILL_HOVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// a new frame of the stack beside a rail starts: no pill has been under the pointer yet
pub fn pill_hover_reset() {
    PILL_HOVER.with(|h| h.set(false));
}

pub fn pill_hovered() -> bool {
    PILL_HOVER.with(|h| h.get())
}

thread_local! {
    /// последняя нарисованная таблетка: какое уведомление, с какой ширины оно начало раскрываться, какой ширины сейчас и когда
    static LAST: std::cell::Cell<Option<(u32, i32, i32, std::time::Instant)>> = const { std::cell::Cell::new(None) };
    /// самая узкая таблетка за время ухода (для проверки, что она сжимается, а не пропадает): -1 — уход не шёл
    static LEAVE_MIN: std::cell::Cell<i32> = const { std::cell::Cell::new(-1) };
}

/// с какой ширины раскрывается таблетка уведомления `id`: если секунду назад на баре была таблетка другого уведомления — с её ширины
/// (одна таблетка перетекает в другую), иначе с 45% полной
fn pill_start(id: u32, full: i32) -> i32 {
    match LAST.with(|l| l.get()) {
        Some((last, start, _, _)) if last == id => start,
        Some((_, _, cur, at)) if at.elapsed().as_secs_f32() < 1.0 => cur,
        _ => (full as f32 * 0.45).round() as i32,
    }
}

/// ширина уходящей таблетки: от полной к 45 % по мере ухода gone (0..1), всё быстрее к концу
pub fn leave_width(full: i32, gone: f32) -> i32 {
    let k = 1.0 - gone.clamp(0.0, 1.0) * gone.clamp(0.0, 1.0);
    (full as f32 * (0.45 + 0.55 * k)).round() as i32
}

/// для сквозной проверки (testdrive.rs): какое уведомление на таблетке, с какой ширины она начала раскрываться, какая сейчас и сколько мс прошло с последней отрисовки
pub fn debug_state(st: &State) -> String {
    let shown = shows(st) as u8;
    match LAST.with(|l| l.get()) {
        Some((id, start, cur, at)) => format!("{id} {start} {cur} {} {shown} {}", at.elapsed().as_millis(), LEAVE_MIN.with(|m| m.get())),
        None => format!("none 0 0 0 {shown} -1"),
    }
}

fn pill_remember(id: u32, start: i32, cur: i32) {
    LAST.with(|l| l.set(Some((id, start, cur, std::time::Instant::now()))));
}

/// одна строка для таблетки: программа, заголовок и, если влезает как строка, текст; без переводов строк
pub fn line(n: &Note) -> String {
    // app and title only: the body is for the card (hover or click), the pill stays short and calm
    let s = format!("{} · {}", if n.app.is_empty() { crate::i18n::tr("система").to_string() } else { n.app.to_lowercase() }, n.summary);
    s.replace(['\n', '\r'], " ")
}


/// every size of the island's content (pill, volume capsule, message card, icon tile), derived from the bar's thickness and nothing else, so
/// the pill, the volume and brightness capsule, the player and the message never disagree and a thin or thick bar scales them all
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    /// the widest an arriving pill gets, and the narrowest
    pub pill_max: i32,
    pub pill_min: i32,
    /// the volume / brightness capsule
    pub osd_w: i32,
    /// the message card
    pub card_w: i32,
    /// the kind-glyph tile in a pill
    pub tile: i32,
}

pub fn metrics(bar_h: i32) -> Metrics {
    Metrics { pill_max: (bar_h * 6).clamp(180, 320), pill_min: (bar_h * 15 / 4).clamp(110, 200), osd_w: crate::osd::width_for(bar_h), card_w: crate::toast::width_for(bar_h), tile: (bar_h - 10).clamp(16, 22) }
}

/// where a surface that hangs beside a vertical rail goes: (from the top of the screen, from the screen edge the rail is on), both of the
/// surface's own rectangle. The rail is `br` on an output `out`; a stack starts a little under the rail's top (clear of its rounded end), a
/// capsule (`centred`) stands on the middle of the rail; neither leaves the screen
pub fn side_place(br: R, left: bool, out: (i32, i32), surf: (i32, i32), centred: bool) -> (i32, i32) {
    let top = if centred { br.y + br.h / 2 - surf.1 / 2 } else { br.y + SIDE_TOP };
    // one column over the rail's own border, so the card can cover it and the two read as one shape
    let inset = if left { br.right() - SEAM } else { out.0 - br.x - SEAM };
    (top.clamp(0, (out.1 - surf.1).max(0)), inset.clamp(0, out.0))
}

/// the column of the surface that lies over the rail's border
pub const SEAM: i32 = 1;

/// how far under the rail's top end a stack of beside-the-rail cards starts (the fillet needs the straight part of the rail)
pub const SIDE_TOP: i32 = 14;

/// the height of a capsule beside the rail (the pill of a short note, the volume capsule): a little under the rail's thickness, 28..44
pub fn side_h(bar_h: i32) -> i32 {
    (bar_h - 6).clamp(28, 44)
}

/// the kind tile of a pill of height `h`
fn side_tile(h: i32) -> i32 {
    (h - 8).clamp(16, 22)
}

/// which side of a drawing the flat edge of a hanging shape is on: the rail's side, turned round when the whole surface is mirrored
/// (right-to-left languages mirror the canvas, so what is drawn at the left lands at the right)
pub fn flat_left(bar_pos: &str, mirrored: bool) -> bool {
    (bar_pos == "left") != mirrored
}

/// the width of the pill of a short note beside a vertical rail: the kind tile, the one line, the chips; as wide as the content needs
/// between the pill minimum and maximum of the bar's metrics
pub fn side_pill_w(f: &mut crate::font::Fonts, n: &Note, bar_h: i32) -> i32 {
    let m = metrics(bar_h);
    let (count, extra) = chips_of(n);
    let chips = chip_w(f, &count) + chip_w(f, &extra);
    let tile = side_tile(side_h(bar_h));
    let text = f.elide(PX, &line(n), m.pill_max - 36 - tile - 8 - chips);
    pill_width(tile + 8 + f.width(PX, &text) + chips, 4096, bar_h)
}

fn chips_of(n: &Note) -> (String, String) {
    (if n.count > 1 { format!("×{}", n.count) } else { String::new() }, n.progress.map(|p| format!("{}%", p.min(100))).unwrap_or_default())
}

fn chip_w(f: &mut crate::font::Fonts, c: &str) -> i32 {
    if c.is_empty() { 0 } else { f.width(PX, c) + 8 }
}

/// the pill of a short note beside a vertical rail, drawn inside the capsule `r` (the shape and its fillets are the caller's): the kind tile,
/// the app in the quiet tone and the title in the loud one, the repeat count and the percent as chips, a thin progress line on the bottom
/// edge; under the pointer the copy / snooze / close buttons take the right end. Reports the pointer to the card logic (hover drops the card)
pub fn side_pill(ui: &mut Ui, st: &State, n: &Note, r: R) {
    let t = ui.t;
    let (count, pct) = chips_of(n);
    let accent = if n.critical { t.ember } else { t.red };
    let hov = ui.hover(r);
    PILL_HOVER.with(|h| h.set(h.get() || hov));
    let buttons = st.set.island_hover && hov;
    let pad = 12;
    let side = side_tile(r.h);
    let tile = R::new(r.x + pad, r.y + (r.h - side) / 2, side, side);
    if n.icon.is_empty() {
        if neri_px::frames::scoped("notif", if n.critical { "critical" } else { "info" }, true) {
            crate::widgetpanel::round_fill(ui, tile, side / 4 + 2, accent.alpha(if n.critical { 0.22 } else { 0.14 }));
        }
        let name = if crate::gfx::vector_icons() || neri_px::gfx::icon7(crate::notif::kind_icon(n)).is_some() { crate::notif::kind_icon(n) } else { "bell" };
        crate::orbitkit::glyph(ui, name, tile, side - 8, accent);
    } else {
        let icon = n.icon.clone();
        ui.app_icon(&icon, tile.x + (side - 16) / 2, r.y + (r.h - 16) / 2, 16, 1.0);
    }
    let (bw, bh) = hover_buttons_size(r.h);
    let bw = bw + bh;
    let mut right = r.right() - pad;
    if buttons {
        let b = R::new(r.right() - bw - 6, r.y + (r.h - bh) / 2, bw, bh);
        pill(ui, b, bh / 2, t.surface, t.border);
        for (i, (icon, act)) in [("copy", Act::NotifCopy(n.id)), ("clock", Act::NotifSnooze(n.id)), ("close", Act::NotifDismiss(n.id))].into_iter().enumerate() {
            let cell = R::new(b.x + i as i32 * (bw / 3), b.y, bw / 3, bh);
            crate::popkit::icon_in(ui, icon, cell, 14, if ui.hover(cell) { t.text_hi } else { t.text_dim });
            ui.zone(cell, act, Cur::Pointer);
        }
        right = b.x - 6;
    } else {
        for (chip, col) in [(&pct, t.text_faint), (&count, t.red)] {
            if !chip.is_empty() {
                let cw = ui.w(PX, chip);
                right -= cw;
                ui.text_in(PX, R::new(right, r.y, cw + 4, r.h), chip, col);
                right -= 8;
            }
        }
    }
    let x = tile.right() + 8;
    let room = (right - x).max(24);
    let shown = ui.f.elide(PX, &line(n), room);
    let app_len = shown.find(" · ").map(|i| i + " · ".len()).unwrap_or(0);
    // a mirrored canvas (right-to-left) would swap the two pieces: there the line is one text
    if app_len > 0 && !ui.cv.mirror {
        let (a, b) = shown.split_at(app_len);
        let aw = ui.w(PX, a);
        ui.text_in(PX, R::new(x, r.y, aw + 4, r.h), a, t.text_dim);
        ui.text_in(PX, R::new(x + aw, r.y, (room - aw).max(0) + 4, r.h), b, t.text_hi);
    } else {
        ui.text_in(PX, R::new(x, r.y, room + 4, r.h), &shown, t.text_hi);
    }
    if let Some(p) = n.progress {
        let lw = (r.w - 2 * pad - r.h / 2).max(0);
        let lx = r.x + pad + r.h / 4;
        ui.cv.fill(R::new(lx, r.bottom() - 4, lw, 2), t.border);
        ui.cv.fill(R::new(lx, r.bottom() - 4, lw * p.min(100) as i32 / 100, 2), accent);
    }
}

/// ширина таблетки с полным содержимым `inner` px: поля с обеих сторон, не уже 150 и не шире 520 или бара
pub fn pill_width(inner: i32, bar_w: i32, bar_h: i32) -> i32 {
    // never wider than the metrics' cap or a quarter of the bar (a long title is cut with an ellipsis, the full text is in the card and the tooltip)
    let m = metrics(bar_h);
    (inner + 36).clamp(m.pill_min, (bar_w / 4).clamp(m.pill_min, m.pill_max))
}

/// просвет между содержимым выемки (часы) и таблеткой острова внутри неё
pub const NOTCH_GAP: i32 = 10;

/// `inset`: таблетка стоит внутри плашки выемки, а не прямо на баре: она заполняет отведённый ей отрезок целиком (место под неё
/// выемка отвела сама), без второй рамки плашки поверх рамки выемки
pub fn draw(ui: &mut Ui, st: &State, w: i32, bar_h: i32, span: (i32, i32), inset: bool) {
    if !on(st) {
        return;
    }
    // text on a thin bar plate: the readability guard lifts the ink against the worst backdrop (same rule as the pop-ups)
    let t = {
        let mut t = ui.t;
        if let Some(back) = t.scrim_for(plate_alpha_of(&st.set, inset, t.glass)) {
            if st.set.readability_guard {
                crate::bar::lift_ink(&mut t, back);
            }
        }
        t
    };
    // у плавающего и раздельного бара таблетка — такая же плашка, как соседние: той же высоты и стиля (раньше была ниже и капсулой)
    let plated = (st.set.bar_float || st.set.bar_split) && !inset;
    let ph = if plated { bar_h } else { bar_h - 10 };
    let py = (bar_h - ph) / 2;
    let outer_opacity = ui.cv.opacity;
    if matches!(pick(st), Pick::Osd(_)) {
        let a = osd_fade(st);
        if a < 1.0 {
            ui.anim = true;
        }
        ui.cv.opacity = outer_opacity * a;
    }
    match pick(st) {
        Pick::Nothing => {}
        Pick::Note(n, more, gone) => {
            // reduce motion (and animations off): the pill appears and goes at once, it does not widen or shrink
            let motion = st.set.anim();
            let gone = if motion { gone } else { 0.0 };
            let icon_w = 22;
            let (count, extra) = (if n.count > 1 { format!("×{}", n.count) } else { String::new() }, if more > 0 { format!("+{more}") } else { String::new() });
            let pct = n.progress.map(|p| format!("{}%", p.min(100))).unwrap_or_default();
            let (extra, count) = (if pct.is_empty() { extra } else if extra.is_empty() { pct.clone() } else { format!("{pct} {extra}") }, count);
            let chips = if count.is_empty() { 0 } else { ui.w(PX, &count) + 8 } + if extra.is_empty() { 0 } else { ui.w(PX, &extra) + 8 };
            let room = (span.1 - span.0).min(metrics(bar_h).pill_max) - 36 - icon_w - chips;
            let text = ui.f.elide(PX, &line(n), room);
            let inner = icon_w + ui.w(PX, &text) + chips;
            let (px, full) = placed(inset, pill_width(inner, w, bar_h), span, w);
            let cx = px + full / 2;
            let age = n.born.elapsed().as_secs_f32();
            // the motion tokens: OutBack on the width (a small overshoot, never past the slot), the content fades in after the shape
            let m = self::motion(st);
            let dur = m.normal(neri_px::motion::Group::Popup) / 1000.0;
            let tt = if motion && dur > 0.0 { (age / dur).min(1.0) } else { 1.0 };
            let e = if tt >= 1.0 { 1.0 } else { m.back(tt, neri_px::motion::OVERSHOOT_BUTTON) };
            let content_a = ((tt - 0.35) / 0.65).clamp(0.0, 1.0);
            if motion && (tt < 1.0 || gone > 0.0) {
                ui.anim = true;
            }
            // раскрытие: с ширины прежней таблетки (или 45%) до полной; уход: сжатие и угасание
            let start = pill_start(n.id, full);
            let cur = if gone > 0.0 {
                leave_width(full, gone)
            } else {
                ((start as f32 + (full - start) as f32 * e).round() as i32).min(full + if inset { 0 } else { 6 })
            };
            pill_remember(n.id, start, cur);
            LEAVE_MIN.with(|m| m.set(if gone > 0.0 { if m.get() < 0 { cur } else { m.get().min(cur) } } else { -1 }));
            let prev_opacity = ui.cv.opacity;
            if gone > 0.0 {
                ui.cv.opacity = prev_opacity * (1.0 - gone * gone);
            }
            let r = R::new(cx - cur / 2, py, cur, ph);
            // the plate keeps the bar's own border; only an urgent message gets a bright one (and the icon keeps the accent)
            let accent = if n.critical { t.ember } else { t.red };
            let edge = if n.critical { t.ember } else { t.border };
            paint_plate(ui, st, r, plated && !n.critical, inset, edge);
            let buttons = st.set.island_hover && gone == 0.0 && cur >= full - 4 && ui.hover(r);
            // содержимое — в полном размере, раскрывается из середины
            let shape_opacity = ui.cv.opacity;
            ui.cv.opacity = shape_opacity * content_a;
            ui.cv.push_clip(r);
            let x = cx - full / 2 + 18;
            if n.icon.is_empty() {
                // the kind of message on a small rounded tile (a faint accent tint for an urgent one): mail, chat, download, calendar, bell
                let side = metrics(bar_h).tile.min(ph - 4);
                let tile = R::new(x - 3, py + (ph - side) / 2, side, side);
                if neri_px::frames::scoped("notif", if n.critical { "critical" } else { "info" }, true) {
                        crate::widgetpanel::round_fill(ui, tile, side / 4 + 2, accent.alpha(if n.critical { 0.22 } else { 0.14 }));
                }
                let name = if crate::gfx::vector_icons() || neri_px::gfx::icon7(crate::notif::kind_icon(n)).is_some() { crate::notif::kind_icon(n) } else { "bell" };
                crate::orbitkit::glyph(ui, name, tile, side - 8, accent);
            } else {
                let icon = n.icon.clone();
                ui.app_icon(&icon, x, py + (ph - 16) / 2, 16, 1.0);
            }
            // under the pointer the buttons take the right end: the text is shortened to end before them
            let shown = if buttons {
                let (bw, bh) = hover_buttons_size(ph);
                let bw = bw + bh;
                let avail = (full - 36 - icon_w - chips - bw - 8).max(40);
                let tw = ui.w(PX, &text);
                ui.f.elide(PX, &text, avail.min(tw))
            } else {
                // one line that fits: a longer one ends with an ellipsis (the whole text is in the card on hover)
                let avail = (full - 36 - icon_w - chips).max(40);
                ui.f.elide(PX, &text, avail)
            };
            // two tones: the app in the quiet colour, the title in the loud one
            let app_len = shown.find(" · ").map(|i| i + " · ".len()).unwrap_or(0);
            if app_len > 0 {
                let (a, b) = shown.split_at(app_len);
                let aw = ui.w(PX, a);
                ui.text_in(PX, R::new(x + icon_w, py, aw + 4, ph), a, t.text);
                ui.text_in(PX, R::new(x + icon_w + aw, py, full, ph), b, t.text_hi);
            } else {
                ui.text_in(PX, R::new(x + icon_w, py, full, ph), &shown, t.text);
            }
            // a message with a value (download, copy): a thin bar along the bottom edge of the pill
            if let Some(p) = n.progress {
                let tw = (cur - 28).max(0);
                ui.cv.fill(R::new(cx - cur / 2 + 14, py + ph - 4, tw, 2), t.border);
                ui.cv.fill(R::new(cx - cur / 2 + 14, py + ph - 4, tw * p.min(100) as i32 / 100, 2), accent);
            }
            let mut cxr = cx + full / 2 - 18;
            for (chip, col) in [(&extra, t.text_faint), (&count, t.red)] {
                if !chip.is_empty() {
                    let cw = ui.w(PX, chip);
                    cxr -= cw;
                    ui.text_in(PX, R::new(cxr, py, cw + 4, ph), chip, col);
                    cxr -= 8;
                }
            }
            // уходящая таблетка уже не ловит нажатий; зоны кнопок ниже добавлены позже и перехватывают свои щелчки (последняя зона сверху)
            if gone == 0.0 {
                PILL_HOVER.with(|h| h.set(ui.hover(r)));
                let drops_on_click = st.set.notif_drop_on == "click" && st.set.notif_style != "card";
                ui.zone(r, if drops_on_click && !st.notifs.expanded { Act::PillExpand } else { Act::NotifClick(n.id) }, Cur::Pointer);
            }
            // под курсором на готовой таблетке справа две кнопки: отложить на 10 минут и закрыть

            if buttons {
                let (bw, bh) = hover_buttons_size(ph);
                let bw = bw + bh; // copy, snooze, close
                let b = R::new(r.right() - bw - 6, py + (ph - bh) / 2, bw, bh);
                pill(ui, b, bh / 2, t.surface, t.border);
                for (i, (icon, act)) in [("copy", Act::NotifCopy(n.id)), ("clock", Act::NotifSnooze(n.id)), ("close", Act::NotifDismiss(n.id))].into_iter().enumerate() {
                    let cell = R::new(b.x + i as i32 * (bw / 3), b.y, bw / 3, bh);
                    let hot = ui.hover(cell);
                    crate::popkit::icon_in(ui, icon, cell, 14, if hot { t.text_hi } else { t.text_dim });
                    ui.zone(cell, act, Cur::Pointer);
                }
            }
            ui.cv.pop_clip();
            ui.cv.opacity = prev_opacity;

        }
        Pick::Osd("media") => {
            let me = &st.media;
            let label = if me.artist.is_empty() { me.title.clone() } else { format!("{} — {}", me.artist, me.title) };
            let (bw, bh) = hover_buttons_size(ph);
            let tw = ui.w(PX, &label);
            let (px, full) = placed(inset, pill_width(22 + tw, w, bar_h), span, w);
            let r = R::new(px, py, full, ph);
            paint_plate(ui, st, r, plated, inset, t.border);
            let hov = st.set.island_hover && ui.hover(r);
            let x = px + 18;
            ui.cv.icon("music", x, py + (ph - 14) / 2, 2, t.red);
            let avail = (full - 36 - 22 - if hov { bw + 8 } else { 0 }).max(40);
            let shown = ui.f.elide(PX, &label, avail);
            ui.text_in(PX, R::new(x + 22, py, avail + 4, ph), &shown, t.text);
            // a thin line along the bottom edge: how far the track is (from the player's position)
            if me.length > 0.0 {
                let lw = (full - 28).max(0);
                ui.cv.fill(R::new(px + 14, py + ph - 4, lw, 2), t.border);
                ui.cv.fill(R::new(px + 14, py + ph - 4, (lw as f64 * (me.now_pos() / me.length).clamp(0.0, 1.0)) as i32, 2), t.red);
            }
            if hov {
                let b = R::new(r.right() - bw - 6, py + (ph - bh) / 2, bw, bh);
                pill(ui, b, bh / 2, t.surface, t.border);
                for (k, (icon, act)) in [(if me.playing() { "pause" } else { "play" }, Act::MediaPlay), ("next", Act::MediaNext)].into_iter().enumerate() {
                    let cell = R::new(b.x + k as i32 * (bw / 2), b.y, bw / 2, bh);
                    let hot = ui.hover(cell);
                    ui.cv.icon(icon, cell.x + (cell.w - 14) / 2, cell.y + (cell.h - 14) / 2, 2, if hot { t.text_hi } else { t.text_dim });
                    ui.zone(cell, act, Cur::Pointer);
                }
            }
        }
        Pick::Osd(kind) if crate::orbitkit::on(st) => {
            // the same capsule as the floating OSD, as wide as it and as high as the pill
            let m = crate::osd::model(st, kind);
            let (px, full) = placed(inset, metrics(bar_h).osd_w.min(span.1 - span.0).max(MIN_PILL.min(metrics(bar_h).osd_w)), span, w);
            let r = R::new(px, py, full, ph);
            paint_plate(ui, st, r, plated, inset, t.border);
            crate::osd::content(ui, st, r, &m);
        }
        Pick::Osd(kind) => {
            let (icon, label, value, warn): (&str, String, Option<f32>, bool) = match kind {
                "volume" => {
                    let a = &st.audio;
                    (if a.muted { "mute" } else { "speaker" }, if a.muted { crate::i18n::tr("тишина").to_string() } else { format!("{}%", (a.volume * 100.0).round()) }, Some(if a.muted { 0.0 } else { a.volume as f32 }), a.volume > 1.0)
                }
                "bright" => {
                    let v = st.bright.unwrap_or(0.0);
                    ("sun", format!("{}%", (v * 100.0).round()), Some(v), false)
                }
                "curtain" => {
                    let on = st.curtain.is_some();
                    (if on { "lock" } else { "eye" }, crate::i18n::tr(if on { "экран скрыт в трансляции" } else { "экран снова виден" }).to_string(), None, false)
                }
                _ => ("kb", st.niri.kb_names.get(st.niri.kb_idx).cloned().unwrap_or_else(|| st.niri.kb_short()), None, false),
            };
            let gauge_w = if value.is_some() { 120 } else { 0 };
            let lw = ui.w(PX, &label);
            let inner = 22 + if gauge_w > 0 { gauge_w + 10 } else { 0 } + lw;
            let (px, full) = placed(inset, pill_width(inner, w, bar_h), span, w);
            let cx = px + full / 2;
            let r = R::new(cx - full / 2, py, full, ph);
            paint_plate(ui, st, r, plated, inset, t.border);
            let x = cx - full / 2 + 18;
            ui.cv.icon(icon, x, py + (ph - 14) / 2, 2, t.red);
            let mut x2 = x + 22;
            if let Some(v) = value {
                ui.cv.gauge(R::new(x2, py + (ph - 8) / 2, gauge_w, 8), 12, v.clamp(0.0, 1.0), if warn { t.ember } else { t.red }, t.surface_hi.lerp(t.border, 0.45), 2);
                x2 += gauge_w + 10;
            }
            ui.text_in(PX, R::new(x2, py, full - (x2 - r.x) - 12, ph), &label, if value.is_some() { t.text } else { t.text_dim });
        }
    }
    ui.cv.opacity = outer_opacity;
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_leaving_pill_shrinks_steadily_to_45_percent() {
        let w: Vec<i32> = (0..=10).map(|i| super::leave_width(300, i as f32 / 10.0)).collect();
        assert_eq!(w[0], 300);
        assert_eq!(*w.last().unwrap(), 135);
        assert!(w.windows(2).all(|p| p[1] <= p[0]), "never grows: {w:?}");
        assert!(w[5] < w[1], "and visibly shrinks in the middle");
    }

    #[test]
    fn the_pill_stays_inside_the_free_part_of_a_crowded_bar() {
        assert_eq!(super::span_pill(300, (0, 1920), 1920), (810, 300), "empty bar: centred");
        // много окон слева: свободно только 700..1500 — таблетка сдвигается и не заходит на модули
        let (x, w) = super::span_pill(300, (700, 1500), 1920);
        assert!(x >= 700 && x + w <= 1500, "{x} {w}");
        let (x, w) = super::span_pill(900, (700, 1000), 1920);
        assert_eq!((x, w), (700, 300), "never wider than the free span");
    }

    #[test]
    fn inside_the_notch_the_pill_fills_its_slot_and_never_touches_the_clock() {
        // слот отведён выемкой после содержимого и просвета: таблетка занимает его целиком, а не ползёт к краю
        let (x, w) = super::placed(true, 236, (1100, 1400), 1920);
        assert_eq!((x, w), (1100, 300));
        // на баре — по середине свободного отрезка
        assert_eq!(super::placed(false, 300, (0, 1920), 1920), (810, 300));
        // содержимое прижато к левому полю, таблетка — правее на просвет: часы и рамка не соприкасаются
        let (pad, content) = (14, 120);
        let slot_x0 = pad + content + super::NOTCH_GAP;
        assert!(super::placed(true, 150, (slot_x0, slot_x0 + 300), 1920).0 >= pad + content + 8);
    }

    #[test]
    fn the_surface_and_global_values_resolve_by_the_chosen_mode() {
        assert_eq!(effective(Some(1), Some(2), "surface"), Some(1));
        assert_eq!(effective(Some(1), Some(2), "global"), Some(2));
        assert_eq!(effective(None, Some(2), "surface"), Some(2));
        assert_eq!(effective(Some(1), None, "global"), Some(1));
        assert_eq!(effective::<i32>(None, None, "surface"), None);
    }

    #[test]
    fn the_island_keeps_its_old_look_until_something_is_set() {
        let mut s = crate::config::Settings::default();
        assert!(!custom_look(&s));
        s.island_style = "capsule".into();
        assert!(custom_look(&s));
        s.island_style = "plate".into();
        s.island_radius = 6;
        assert!(custom_look(&s));
    }

    #[test]
    fn a_critical_message_goes_first_and_the_rest_are_counted() {
        assert_eq!(super::top_index(&[false, false, true]), 2);
        assert_eq!(super::top_index(&[false, true, true]), 1, "two critical: the older one");
        assert_eq!(super::top_index(&[false, false]), 0);
        assert_eq!(super::top_index(&[]), 0);
    }

    #[test]
    fn the_plate_opacity_is_the_notch_s_own_inside_it() {
        let mut s = crate::config::Settings::default();
        s.bar_alpha = 0.4;
        s.bar_notch_alpha = 0.7;
        assert_eq!(super::plate_alpha_of(&s, true, 0.9), 0.7);
        assert_eq!(super::plate_alpha_of(&s, false, 0.9), 0.4);
        s.bar_alpha = 0.0;
        assert_eq!(super::plate_alpha_of(&s, false, 0.9), 0.9);
    }

    #[test]
    fn the_hover_buttons_fit_in_the_pill_and_are_two_cells() {
        let (w, h) = super::hover_buttons_size(34);
        assert!(h <= 34 - 8 && w >= 2 * h, "{w}x{h}");
        assert!(super::hover_buttons_size(10).1 >= 16, "never smaller than a finger-sized icon");
    }

    use super::*;
    use std::time::Instant;

    fn note(app: &str, summary: &str, body: &str) -> Note {
        Note { id: 1, app: app.into(), icon: String::new(), summary: summary.into(), body: body.into(), actions: vec![], critical: false, image: None, born: Instant::now(), time: "12:00".into(), life: 7.0, left: 7.0, count: 1, progress: None, entry: String::new(), open: String::new() }
    }

    #[test]
    fn a_short_note_is_a_single_line_pill_and_a_long_one_hangs_a_card() {
        assert!(!rich(&note("mail", "New mail", "From Sam")));
        assert!(!rich(&note("neri", "Plugged in", "")));
        assert!(rich(&note("mail", "Report", &"x".repeat(80))), "a long body needs room");
        assert!(rich(&note("mail", "Report", "line one\nline two")));
        let mut n = note("mail", "Report", "");
        n.actions = vec![("open".into(), "open".into())];
        assert!(rich(&n), "buttons need a card");
        n.actions = vec![("default".into(), "open".into())];
        assert!(!rich(&n), "the default action is the click on the pill itself");
    }

    #[test]
    fn the_line_joins_app_summary_and_a_short_text_without_breaks() {
        assert_eq!(line(&note("Steam", "Download complete", "Cyberpunk is ready")), "steam · Download complete", "no body in the pill");
        assert_eq!(line(&note("steam", "Done", "")), "steam · Done");
        let l = line(&note("a", "multi\nline", ""));
        assert!(!l.contains('\n'));
        // длинный текст не склеивается в строку: его место — карточка
        assert_eq!(line(&note("a", "s", &"y".repeat(80))), "a · s");
    }

    #[test]
    fn the_pill_is_never_tiny_or_wider_than_the_bar() {
        assert_eq!(pill_width(10, 1920, 40), 150);
        assert_eq!(pill_width(2000, 1920, 40), 240, "a long title stops at 240 px");
        assert_eq!(pill_width(2000, 800, 40), 200, "and at a quarter of a narrow bar");
        assert_eq!(pill_width(2000, 300, 40), 150, "never narrower than the minimum");
        assert_eq!(pill_width(200, 1920, 40), 236);
        assert_eq!(pill_width(120, 1920, 40), 156);
    }

    #[test]
    fn every_island_size_comes_from_the_bar_and_grows_with_it() {
        let m40 = metrics(40);
        assert_eq!((m40.pill_max, m40.pill_min, m40.osd_w, m40.card_w), (240, 150, 280, 352), "the usual bar keeps the spec sizes");
        let mut last = metrics(24);
        for h in 25..=80 {
            let m = metrics(h);
            assert!(m.pill_max >= last.pill_max && m.pill_min >= last.pill_min && m.osd_w >= last.osd_w && m.card_w >= last.card_w && m.tile >= last.tile, "{h}: nothing shrinks as the bar grows");
            assert!(m.pill_min < m.pill_max && m.tile <= h - 4 + 2, "{h}");
            last = m;
        }
    }

    #[test]
    fn a_title_of_any_length_in_any_language_fits_the_short_pill() {
        let mut f = neri_px::font::Fonts::new();
        let words = ["Привет мир ", "Hello world ", "Olá, mundo inteiro "]; // i18n-ok
        for w in words {
            for len in [5usize, 40, 150] {
                let title: String = w.chars().cycle().take(len).collect();
                let l = line(&note("mail", &title, "a long body that never reaches the pill"));
                assert!(!l.contains("long body"));
                let room = metrics(40).pill_max - 36 - 22;
                let shown = f.elide(PX, &l, room);
                assert!(f.width(PX, &shown) <= room, "{len} chars of {w}");
                assert_eq!(pill_width(22 + f.width(PX, &shown), 1920, 40).min(metrics(40).pill_max), pill_width(22 + f.width(PX, &shown), 1920, 40));
            }
        }
    }

    #[test]
    fn the_pill_opens_with_a_small_overshoot_and_settles() {
        let m = neri_px::motion::Motion::new(true, 1.0, false);
        let at = |t: f32| m.back(t, neri_px::motion::OVERSHOOT_BUTTON);
        assert!(at(0.0).abs() < 1e-3);
        assert!(at(0.5) > 0.7, "front-loaded");
        let peak = (1..100).map(|i| at(i as f32 / 100.0)).fold(0.0f32, f32::max);
        assert!(peak > 1.0 && peak < 1.2, "a small overshoot: {peak}");
        assert!((at(1.0) - 1.0).abs() < 1e-3);
        assert_eq!(neri_px::motion::Motion::off().normal(neri_px::motion::Group::Popup), 0.0, "reduce motion: no duration");
    }

    #[test]
    fn a_surface_beside_a_rail_sits_on_its_inner_edge_for_every_bar_and_screen() {
        for left in [true, false] {
            for th in [28, 36, 44, 56] {
                for scale in [1.0f32, 1.5, 2.0] {
                    let out = ((1920.0 / scale).round() as i32, (1080.0 / scale).round() as i32);
                    for float in [0, 8] {
                        let br = if left { R::new(float, float, th, out.1 - 2 * float) } else { R::new(out.0 - float - th, float, th, out.1 - 2 * float) };
                        for (sw, sh, centred) in [(side_h(th) * 8, side_h(th) + 16, true), (400, 300, false), (400, 5000, false)] {
                            let (top, inset) = side_place(br, left, out, (sw, sh), centred);
                            assert!(top >= 0 && top + sh.min(out.1) <= out.1, "{left} {th} x{scale}: top {top}");
                            // the surface starts one column over the rail's border
                            let edge = if left { inset + SEAM } else { out.0 - inset - SEAM };
                            assert_eq!(edge, if left { br.right() } else { br.x }, "{left} {th} x{scale}");
                            if centred {
                                assert!((top + sh / 2 - (br.y + br.h / 2)).abs() <= 1, "centred on the rail");
                            } else if sh < out.1 - SIDE_TOP - float {
                                assert_eq!(top, br.y + SIDE_TOP);
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_flat_side_stays_on_the_rail_when_the_canvas_is_mirrored() {
        assert!(flat_left("left", false) && !flat_left("right", false));
        assert!(!flat_left("left", true) && flat_left("right", true), "mirrored: drawn on the other side, lands on the rail's");
    }

    #[test]
    fn the_capsule_beside_a_rail_grows_with_the_bar_within_its_limits() {
        let mut last = side_h(24);
        for h in 25..=80 {
            let v = side_h(h);
            assert!(v >= last && (28..=44).contains(&v) && v <= h.max(28), "{h}");
            last = v;
        }
        assert_eq!(side_h(40), 34, "the usual bar keeps the spec capsule");
        let mut f = neri_px::font::Fonts::new();
        for h in [28, 40, 56] {
            let long = note("mail", &"Very long title ".repeat(10), "");
            let w = side_pill_w(&mut f, &long, h);
            assert!(w <= metrics(h).pill_max && w >= metrics(h).pill_min, "{h}: {w}");
            assert!(side_pill_w(&mut f, &note("a", "b", ""), h) <= w);
        }
    }
}
