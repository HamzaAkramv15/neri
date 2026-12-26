// Виджеты рабочего стола: свой слой bottom (над обоями, под окнами). Каждый — со своими
// настройками (вид графика, анимация, размер, цвет, подложка…): ПКМ по виджету или
// настройки → виджеты. В режиме расстановки таскаются мышью: видимая часть липнет к краям монитора,
// кресту посередине, барам, соседям и сетке GRID (snap, из neri-lite; с Shift — свободно), сетка — своя
// поверхность под ними (SKind::EditGrid, draw_grid).

use crate::app::{App, SKind, State};
use crate::clock::{local_now, RU_DAY_FULL, RU_MON, RU_MON_NOM};
use crate::config::Widget;
use crate::font::{self, PX};
use crate::gfx::{BoxStyle, C, R};
use crate::menu::{MAct, MItem, MenuState};
use crate::theme::{Theme, WHITE};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shell::WaylandSurface;

pub const SOURCES: &[(&str, &str)] = &[("cpu", "процессор"), ("ram", "память"), ("temp", "температура"), ("gpu", "видеокарта")];
pub const STYLES: &[(&str, &str)] = &[("bars", "столбики"), ("line", "линия"), ("blocks", "клетки"), ("wave", "волна"), ("dots", "точки")];
pub const ANIMS: &[(&str, &str)] = &[("scroll", "бегущий"), ("rise", "рост"), ("flicker", "мерцание"), ("none", "без анимации")];
pub const SIZES: &[(&str, &str)] = &[("s", "маленький"), ("m", "средний"), ("l", "большой")];
pub const COLORS: &[(&str, &str)] = &[("accent", "акцент"), ("bright", "яркий"), ("ok", "зелёный"), ("warn", "жёлтый"), ("text", "белый"), ("#ef5350", "красный"), ("#ff9f43", "оранжевый"), ("#4dd0c8", "бирюзовый"), ("#5aa9ff", "синий"), ("#a78bfa", "фиолетовый"), ("#ff7eb6", "розовый")];

pub fn name_of(list: &[(&'static str, &'static str)], id: &str) -> &'static str {
    list.iter().find(|x| x.0 == id).map(|x| x.1).unwrap_or("?")
}

/// яркость цвета для контраста (WCAG): 0..1
fn luminance(c: C) -> f32 {
    let (r, g, b) = c.rgbf();
    let lin = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// контраст двух цветов (1..21)
fn contrast(a: C, b: C) -> f32 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// цвет, поднятый к белому (на тёмном) или к чёрному (на светлом) ровно настолько, чтобы на `bg` его контраст был не меньше `min`:
/// тёмный акцент (#51597d) на тёмном стекле почти не виден, а акцент менять нельзя — он общий для всего рабочего стола
pub fn readable(c: C, bg: C, min: f32) -> C {
    let toward = if luminance(bg) < 0.4 { C(0xffffffff) } else { C(0xff000000) };
    let mut k = 0.0;
    let mut out = c;
    while contrast(out, bg) < min && k < 1.0 {
        k += 0.05;
        out = c.lerp(toward, k);
    }
    out
}

pub fn color(t: &Theme, c: &str) -> C {
    // свой цвет — «#rrggbb»
    if c.starts_with('#') {
        if let Some(v) = neri_px::theme::parse_hex(c) {
            return C::hex(v);
        }
    }
    match c {
        "bright" => t.ember,
        "ok" => t.ok,
        "warn" => t.warn,
        "text" => t.text,
        // акцент — читаемый на подложке виджета (4,5:1: стекло над яркими обоями светлее фона темы)
        _ => readable(t.red, t.bg, 4.5),
    }
}

pub fn size_of(w: &Widget) -> (i32, i32) {
    if w.cw > 0 && w.ch > 0 {
        return (w.cw + 2 * MARGIN, w.ch + RISE + MARGIN);
    }
    crate::widgetkind::canvas(&w.kind, &w.size)
}

/// класс размера (s / m / l) для содержимого у виджета со своим размером: самый большой набор, который помещается в карточку по ширине и по
/// высоте (иначе содержимое вылезало бы за край); не помещается и самый малый — берётся малый
pub fn size_class(w: &Widget) -> &'static str {
    if w.cw <= 0 || w.ch <= 0 {
        return match w.size.as_str() {
            "s" => "s",
            "l" => "l",
            _ => "m",
        };
    }
    let Some(k) = crate::widgetkind::get(&w.kind) else { return "m" };
    // допуск 8 %: прямоугольник чуть меньше набора после перетаскивания по сетке не должен ронять класс
    let fits = |s: &(i32, i32)| w.cw * 108 >= s.0 * 100 && w.ch * 108 >= s.1 * 100;
    ["l", "m", "s"].into_iter().zip([2usize, 1, 0]).find(|(_, i)| fits(&k.sizes[*i])).map_or("s", |(c, _)| c)
}

/// наименьшая карточка вида (px): малый набор без малой доли — меньше содержимому не поместиться
pub fn min_card(kind: &str) -> (i32, i32) {
    let (w, h) = crate::widgetkind::get(kind).map_or((200, 84), |k| k.sizes[0]);
    (((w * 85 / 100) + 7) / 8 * 8, ((h * 85 / 100) + 7) / 8 * 8)
}

pub fn set_opt(w: &mut Widget, key: &str, val: &str) {
    match key {
        "source" => w.source = val.into(),
        "style" => w.style = val.into(),
        "anim" => w.anim = val.into(),
        "size" => {
            w.size = val.into();
            // выбрали размер из набора — свой размер сбрасывается
            w.cw = 0;
            w.ch = 0;
        }
        "color" => w.color = val.into(),
        "panel" => w.panel = val.into(),
        "design" => w.design = val.into(),
        "hours" => w.hours = val.into(),
        "font" => w.font = val.into(),
        "ink" => w.ink = val.into(),
        // own look of the plate: "" = as the shared one
        "radius" => w.radius = val.parse().unwrap_or(-1),
        "border" => w.border = val.parse().unwrap_or(-1),
        "shadow" => w.shadow = val.parse().unwrap_or(-1),
        "alpha" => w.alpha = val.parse().unwrap_or(0.0),
        "blur" => w.blur = val.parse().unwrap_or(-1),
        "refresh" => w.refresh = val.parse().unwrap_or(0),
        "frame" => w.frame = !w.frame,
        "label" => w.label = !w.label,
        "seconds" => w.seconds = !w.seconds,
        "date" => w.date = !w.date,
        "on" => w.on = !w.on,
        _ => {}
    }
}

/// меню виджета: всё, что у него настраивается, из той же схемы, что и панель в настройках (widgetkind.rs)
pub fn widget_menu(w: &Widget) -> Vec<MItem> {
    use crate::widgetkind::{flag, options, value, Opt};
    let id = w.id;
    let (choices, toggles) = options(&w.kind);
    let mut items = vec![];
    for o in choices {
        match o {
            Opt::Choice { key, label, icon, values } => {
                let cur = value(w, key);
                let list: Vec<MItem> = values.iter().map(|(v, n)| MItem::new(n, "", MAct::Widget(id, key, v.to_string())).check(*v == cur)).collect();
                items.push(MItem::sub(&format!("{}: {}", crate::i18n::tr(label), crate::i18n::tr(name_of(values, cur))), icon, list));
            }
            Opt::Script => {
                // скрипты — те же, что модули бара: ~/.config/neri/scripts
                let names: Vec<MItem> = crate::plugins::scripts().into_iter().map(|n| MItem::new(&n, "", MAct::Widget(id, "source", n.clone())).check(n == w.source)).collect();
                if !names.is_empty() {
                    items.push(MItem::sub(&crate::tf!("скрипт: {}", "script: {}", "script: {}", if w.source.is_empty() { "—" } else { &w.source }), "term", names));
                }
            }
            Opt::Toggle { .. } => {}
        }
    }
    for o in toggles {
        if let Opt::Toggle { key, label } = o {
            items.push(MItem::new(label, "", MAct::Widget(id, key, String::new())).check(flag(w, key)));
        }
    }
    items.push(MItem::sep());
    items.push(MItem::new("сохранить как новый дизайн", "plus", MAct::Widget(id, "save-design", String::new())));
    items.push(MItem::new("расставить", "drag", MAct::Widget(id, "edit", String::new())));
    items.push(MItem::new("на место", "reboot", MAct::Widget(id, "reset", String::new())));
    items.push(MItem::new("спрятать", "eye", MAct::Widget(id, "on", String::new())));
    items.push(MItem::new("убрать совсем", "trash", MAct::WidgetDel(id)).danger());
    items
}

// ── погода и скрипт (#6) ────────────────────────────────────────────────────
/// погода на столе: значок, температура, что за погода и где; средний и большой — ещё дни
/// the one empty state of the widgets (nothing playing, no city, no note, no script, nothing connected): a soft accent disc with the
/// glyph, a line of text and an optional dimmer hint, the group centred in the card as a whole. A card too short for the stack lays the
/// disc and the text side by side
pub(crate) fn empty_state(ui: &mut Ui, r: R, icon: &str, title: &str, hint: &str, c: C) {
    let t = ui.t;
    let lh = ui.f.line(PX);
    // a long line (a hint on how to set the widget up, a long language) wraps to two lines instead of being cut
    let room = (r.w - 16).max(40);
    let shown = (ui.tr)(title).to_string();
    let lines = if ui.f.width(PX, &shown) <= room { vec![shown] } else { ui.f.wrap(PX, &shown, room, 2) };
    let hint_h = if hint.is_empty() { 0 } else { lh + 2 };
    let text_h = lines.len() as i32 * lh + hint_h;
    let (disc, gap) = if r.h >= 96 { (44, 10) } else { (32, 10) };
    let stacked = r.h >= disc + gap + text_h + 8;
    let round = |ui: &mut Ui, d: R| {
        // the disc is the accent, the glyph leans toward the text colour so it stays readable on an accent-coloured plate too
        crate::widgetpanel::round_fill(ui, d, d.w / 2, c.alpha(0.16));
        crate::widgetpanel::round_ring(ui, d, d.w / 2, 1, c.alpha(0.34));
        let g = (d.w / 2).max(14) & !1;
        ui.cv.icon_px(icon, d.x + (d.w - g) / 2, d.y + (d.h - g) / 2, g, c.lerp(t.text, 0.5));
    };
    if stacked {
        let top = r.y + (r.h - (disc + gap + text_h)) / 2;
        round(ui, R::new(r.x + (r.w - disc) / 2, top, disc, disc));
        let mut y = top + disc + gap;
        for l in &lines {
            ui.text_center(PX, R::new(r.x, y, r.w, lh), l, t.text);
            y += lh;
        }
        if !hint.is_empty() {
            ui.text_center(PX, R::new(r.x, y + 2, r.w, lh), hint, t.text_faint);
        }
    } else {
        let top = r.y + (r.h - disc) / 2;
        round(ui, R::new(r.x, top, disc, disc));
        let tx = r.x + disc + 12;
        let lines = if ui.f.width(PX, (ui.tr)(title)) <= r.right() - tx { lines } else { let sh = (ui.tr)(title).to_string(); ui.f.wrap(PX, &sh, r.right() - tx, 2) };
        let text_h = lines.len() as i32 * lh + hint_h;
        let mut y = r.y + (r.h - text_h) / 2;
        for l in &lines {
            ui.text_in(PX, R::new(tx, y, r.right() - tx, lh), l, t.text);
            y += lh;
        }
        if !hint.is_empty() {
            ui.text_in(PX, R::new(tx, y + 2, r.right() - tx, lh), hint, t.text_faint);
        }
    }
}

pub(crate) fn weather(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let Some(wt) = crate::weather::ready(st) else {
        // на столе только нейтральная строка: инструкции для настройки на рабочем столе не место
        let msg = crate::weather::status(st, "города ещё нет");
        empty_state(ui, r, "cloud", &msg, "", c);
        return;
    };
    // a tall custom card: the glyph, degrees, words and city stacked and centred, the forecast as rows under them
    if w.cw > 0 && r.h * 100 > r.w * 115 {
        return crate::widgetfit::weather_tall(ui, wt, r, c);
    }
    let (cell, face) = match w.size.as_str() {
        "s" => (4, font::px(32)),
        "l" => (7, font::px(64)),
        _ => (5, font::px(48)),
    };
    // the headline row: the drawn glyph, the big degrees and the words, all centred on one line (the pixel glyph only when no drawing exists)
    let g = cell * 7;
    let lh = ui.f.line(face).max(g);
    let top = r.y + 2;
    let name = crate::weather::icon(wt.code, wt.day);
    if !crate::widgetdesign::weather_glyph(ui, name, (r.x + g / 2, top + lh / 2), g, c) {
        ui.cv.icon(name, r.x, top + (lh - g) / 2, cell, c);
    }
    let x = r.x + g + 14;
    let tw = ui.cv.text(ui.f, face, x, top + (lh - ui.f.line(face)) / 2, &crate::weather::deg(wt.temp), t.text);
    let tx = x + tw + 14;
    let (l1, l2) = (ui.f.line(PX), ui.f.line(PX));
    let by = top + (lh - (l1 + 2 + l2)) / 2;
    ui.text_in(PX, R::new(tx, by, r.right() - tx, l1), crate::weather::text(wt.code), t.text_dim);
    ui.cv.text_in(ui.f, PX, R::new(tx, by + l1 + 2, r.right() - tx, l2), &wt.place, t.text_faint);
    let n = match w.size.as_str() {
        "s" => 0,
        "l" => 5,
        _ => 4,
    }
    .min(wt.days.len());
    if n == 0 {
        return;
    }
    let y = r.bottom() - 54;
    let cw = r.w / n as i32;
    for (i, d) in wt.days.iter().take(n).enumerate() {
        let b = R::new(r.x + i as i32 * cw, y, cw, 54);
        ui.text_center(PX, R::new(b.x, b.y, b.w, 16), crate::weather::day_name(i, d), t.text_dim);
        let dn = crate::weather::icon(d.code, true);
        if !crate::widgetdesign::weather_glyph(ui, dn, (b.x + b.w / 2, b.y + 26), 16, c) {
            ui.cv.icon(dn, b.x + b.w / 2 - 7, b.y + 18, 2, c);
        }
        ui.cv.text_center(ui.f, PX, R::new(b.x, b.y + 36, b.w, 16), &format!("{} {}", crate::weather::deg(d.hi), crate::weather::deg(d.lo)), t.text_faint);
    }
}

/// bluetooth на столе (#36): подключённые устройства с зарядом; щелчок — настройки → bluetooth
fn bt(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let s = &st.bt;
    ui.zone(r, Act::BtSettings, Cur::Pointer);
    let on: Vec<&crate::net::BtDev> = s.devices.iter().filter(|d| d.connected).collect();
    let head = if !s.present { "нет адаптера".to_string() } else if !s.powered { crate::i18n::tr("выключен").to_string() } else if on.is_empty() { crate::i18n::tr("ничего не подключено").to_string() } else { crate::tf!("подключено {}", "{} connected", "{} conectados", on.len()) };
    if on.is_empty() {
        empty_state(ui, r, "bt", &head, "", c);
        return;
    }
    ui.cv.icon("bt", r.x, r.y + 2, 2, c);
    ui.text_in(PX, R::new(r.x + 22, r.y, r.w - 22, 18), &head, t.text_dim);
    let n = match w.size.as_str() {
        "s" => 1,
        "l" => 4,
        _ => 3,
    };
    let mut y = r.y + 26;
    let shown = on.len().min(n).max(1) as i32;
    // roomy rows when there are few devices: the icon larger, the battery as a bar under the name
    let rh = ((r.bottom() - y) / shown).clamp(26, 46);
    let roomy = rh >= 40;
    for d in on.into_iter().take(n) {
        if y + 20 > r.bottom() {
            break;
        }
        let top = if roomy { y + 2 } else { y };
        ui.cv.icon(d.icon7(), r.x, if roomy { y + (rh - 21) / 2 - 2 } else { y + 3 }, if roomy { 3 } else { 2 }, c);
        let ix = if roomy { 34 } else { 22 };
        let right = if d.battery.is_some() { if roomy { 48 } else { 70 } } else { 0 };
        ui.text_in(PX, R::new(r.x + ix, top, r.w - ix - right, 20), &d.name, t.text);
        if let Some(p) = d.battery {
            let col = if p <= 15 { t.warn } else { c };
            if roomy {
                ui.text_right(PX, R::new(r.right() - 44, top, 44, 20), &format!("{p}%"), t.text);
                let track = R::new(r.x + ix, top + 26, r.w - ix, 6);
                ui.cv.rounded(track, 3, t.text_faint.alpha(0.26));
                ui.cv.rounded(R::new(track.x, track.y, ((track.w * p as i32 / 100).max(6)).min(track.w), 6), 3, col);
            } else {
                ui.cv.battery(r.right() - 66, y + 3, 2, p as f32 / 100.0, neri_px::gfx::BatteryColors { body: t.text_dim, fill: col, empty: t.surface_hi.lerp(t.border, 0.45) });
                ui.text_right(PX, R::new(r.right() - 40, y, 40, 20), &format!("{p}%"), t.text);
            }
        }
        y += rh;
    }
}

/// вывод скрипта из ~/.config/neri/scripts на столе: значок и строки текста (как модуль бара,
/// «\n» в JSON-поле text — новая строка); click — по щелчку
fn script(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let p = st.plugins.shown.get(&format!("x:{}", w.source));
    let Some(p) = p.filter(|p| !p.text.is_empty() || !p.icon.is_empty()) else {
        let msg = if w.source.is_empty() { crate::i18n::tr("скрипт не выбран: настройки виджета → скрипт").to_string() } else { crate::tf!("{}: ждёт вывода", "{}: waiting for output", "{}: aguardando saída", w.source) };
        empty_state(ui, r, "term", &msg, "", c);
        return;
    };
    let (cell, face) = match w.size.as_str() {
        "s" => (2, PX),
        "l" => (4, crate::font::PX24),
        _ => (3, PX),
    };
    let col = if p.color.is_empty() { c } else { crate::plugins::color(&t, &p.color) };
    let icon = !p.icon.is_empty() && crate::gfx::icon7(&p.icon).is_some();
    let x = if icon {
        ui.cv.icon(&p.icon, r.x, r.y + 2, cell, col);
        r.x + cell * 7 + 10
    } else {
        r.x
    };
    let lh = ui.f.line(face) + 4;
    let mut y = r.y;
    for (i, l) in p.text.lines().enumerate() {
        if y + lh > r.bottom() + 4 {
            break;
        }
        ui.cv.text_in(ui.f, face, R::new(x, y, r.right() - x, lh), l, if i == 0 { col } else { t.text_dim });
        y += lh;
    }
    if !p.click.is_empty() {
        ui.zone(r, Act::Plug(p.click.clone()), Cur::Pointer);
    }
}

// ── графики ─────────────────────────────────────────────────────────────────
/// график по точкам 0..1 (старые слева). phase 0..1 — доля секунды до следующей точки.
#[allow(clippy::too_many_arguments)]
pub fn graph(ui: &mut Ui, r: R, data: &[f32], style: &str, anim: &str, phase: f32, c: C, mirror_c: Option<(&[f32], C)>) {
    let t = ui.t;
    let col = match style {
        "line" | "dots" => 3,
        "blocks" => 6,
        _ => 4,
    };
    let n = (r.w / col) as usize + 2;
    let pts: Vec<f32> = data.iter().rev().take(n).rev().copied().collect();
    // бегущий график: сдвиг на долю столбца, по 2 px
    let shift = if anim == "scroll" { ((phase * col as f32 / 2.0).floor() as i32) * 2 } else { 0 };
    // рост: свежая точка вырастает ступенями
    let grow = if anim == "rise" { ((phase * 3.0).ceil() / 3.0).min(1.0) } else { 1.0 };
    let cnt = pts.len();
    let base = r.bottom();
    ui.cv.push_clip(r);
    // сетка: редкие точки
    for gy in (r.y..r.bottom()).step_by(8) {
        for gx in (r.x..r.right()).step_by(8) {
            ui.cv.fill(R::new(gx, gy, 1, 1), t.border.fade(0.5));
        }
    }
    let x_of = |i: usize| r.right() - ((cnt - i) as i32) * col - shift + col;
    let val = |i: usize| -> f32 {
        let v = pts[i].clamp(0.0, 1.0);
        if i + 1 == cnt && grow < 1.0 && i > 0 {
            pts[i - 1] + (v - pts[i - 1]) * grow
        } else {
            v
        }
    };
    let mut prev_y: Option<i32> = None;
    for i in 0..cnt {
        let x = x_of(i);
        let v = val(i);
        let newest = i + 1 == cnt;
        let mut cc = c;
        if anim == "flicker" {
            // CRT: свежий столбец вспыхивает, старые тлеют
            let age = (cnt - i) as f32 / cnt as f32;
            cc = c.lerp(t.bg, age * 0.55);
            if newest && (phase * 6.0) as i32 % 2 == 0 {
                cc = t.ember;
            }
        } else if newest {
            cc = c.lerp(WHITE, 0.25);
        }
        let h = (v * r.h as f32).round() as i32;
        match style {
            "line" => {
                let y = base - h.max(1);
                ui.cv.fill(R::new(x, y - 1, col, 2), cc);
                if let Some(py) = prev_y {
                    let (a, b) = (py.min(y), py.max(y));
                    ui.cv.fill(R::new(x, a - 1, 2, b - a + 2), cc);
                }
                // заливка под линией — шахматкой
                for yy in (y + 2..base).step_by(2) {
                    let off = if (yy / 2) % 2 == 0 { 0 } else { 1 };
                    for xx in (x + off..x + col).step_by(2) {
                        ui.cv.fill(R::new(xx, yy, 1, 1), cc.fade(0.35));
                    }
                }
                prev_y = Some(y);
            }
            "dots" => {
                let y = base - h.max(2);
                ui.cv.fill(R::new(x, y, 2, 2), cc);
            }
            "blocks" => {
                let cells = (h / 5).max(if v > 0.01 { 1 } else { 0 });
                for k in 0..cells {
                    let cy = base - (k + 1) * 5;
                    let top = k + 1 == cells;
                    ui.cv.fill(R::new(x, cy + 1, col - 1, 4), if top { cc.lerp(WHITE, 0.2) } else { cc.fade(0.85) });
                }
            }
            "wave" => {
                let mid = r.y + r.h / 2;
                let hh = (h / 2).max(1);
                ui.cv.fill(R::new(x, mid - hh, col - 1, hh * 2), cc.fade(0.85));
                ui.cv.fill(R::new(x, mid - hh, col - 1, 1), cc.lerp(WHITE, 0.3));
            }
            _ => {
                if h > 0 {
                    ui.cv.fill(R::new(x, base - h, col - 1, h), cc.fade(0.8));
                    ui.cv.fill(R::new(x, base - h, col - 1, 2.min(h)), cc.lerp(WHITE, 0.3));
                }
            }
        }
    }
    // вторая серия (сеть: отдача) — контуром поверх
    if let Some((d2, c2)) = mirror_c {
        let p2: Vec<f32> = d2.iter().rev().take(n).rev().copied().collect();
        let cnt2 = p2.len();
        let mut py: Option<i32> = None;
        for (i, v) in p2.iter().enumerate() {
            let x = r.right() - ((cnt2 - i) as i32) * col - shift + col;
            let y = base - (v.clamp(0.0, 1.0) * r.h as f32).round().max(1.0) as i32;
            ui.cv.fill(R::new(x, y - 1, col, 2), c2);
            if let Some(p) = py {
                let (a, b) = (p.min(y), p.max(y));
                ui.cv.fill(R::new(x, a - 1, 2, b - a + 2), c2);
            }
            py = Some(y);
        }
    }
    ui.cv.pop_clip();
    ui.cv.fill(R::new(r.x, r.bottom(), r.w, 1), t.border);
}

/// эквалайзер: полосы 0..1
pub fn viz(ui: &mut Ui, r: R, bands: &[f32], style: &str, c: C, idle: bool) {
    let t = ui.t;
    let n = bands.len().max(1) as i32;
    let bw = (r.w / n).max(2);
    for i in 0..n {
        let v = if idle { 0.04 } else { bands.get(i as usize).copied().unwrap_or(0.0) };
        let x = r.x + i * bw;
        let h = ((v * r.h as f32).round() as i32).max(2);
        match style {
            "wave" => {
                let mid = r.y + r.h / 2;
                ui.cv.fill(R::new(x, mid - h / 2, bw - 1, h.max(2)), c);
            }
            "dots" => {
                ui.cv.fill(R::new(x, r.bottom() - h, bw - 1, 2), c);
            }
            "blocks" => {
                let cells = (h / 4).max(1);
                for k in 0..cells {
                    let top = k + 1 == cells;
                    ui.cv.fill(R::new(x, r.bottom() - (k + 1) * 4 + 1, bw - 1, 3), if top { t.ember } else { c });
                }
            }
            "line" => {
                let y = r.bottom() - h;
                ui.cv.fill(R::new(x, y, bw, 2), c);
            }
            _ => {
                ui.cv.fill(R::new(x, r.bottom() - h, bw - 1, h), c);
                ui.cv.fill(R::new(x, r.bottom() - h, bw - 1, 2), t.ember);
            }
        }
    }
}

thread_local! {
    /// содержимое виджета рисуется в буфер для масштабирования: подложку рисует внешний вызов, в нужном размере и чётко
    static NO_PANEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// подложка виджета и отделка (widgetpanel.rs): стиль свой или общий, непрозрачность и вид — общие
pub(crate) fn panel(ui: &mut Ui, st: &State, w: &Widget, r: R) {
    if NO_PANEL.with(|n| n.get()) {
        return;
    }
    let style = crate::widgetpanel::style_of(w, st).to_string();
    if w.frame {
        crate::widgetpanel::paint_widget(ui, st, w, &style, r);
    }
    // отделка остаётся и без подложки (пузырьки всплывают из пустого места)
    crate::widgetpanel::decorate(ui, st, &st.set.widget_look, &style, r, w.frame);
}

/// карточка своих виджетов (небо, состояние, неделя): та же подложка и отделка, что у всех; метку в углу даёт отделка «метка»
pub(crate) fn card(ui: &mut Ui, st: &State, w: &Widget, r: R, _c: C) {
    panel(ui, st, w, r);
}

/// батарея: заряд крупно, состояние, шкала из клеток, время до разряда/полной, мощность и ёмкость от паспортной
pub(crate) fn draw_battery(ui: &mut Ui, st: &State, w: &Widget, r: R, _c: C) {
    panel(ui, st, w, r);
    let t = ui.t;
    let pad = 16;
    let inner = R::new(pad, pad - 2, r.w - 2 * pad, r.h - 2 * pad + 2);
    let Some(b) = st.sys.bat else {
        ui.text_in(PX, inner, "батареи нет", t.text_faint);
        return;
    };
    let face = font::px(match w.size.as_str() {
        "s" => 40,
        "l" => 56,
        _ => 48,
    });
    let low = b.pct <= 15 && !b.charging && !b.plugged;
    let accent = color(&t, &w.color);
    let tw = ui.text(face, inner.x, inner.y, &format!("{}%", b.pct), if low { color(&t, "warn") } else { t.text });
    let state = crate::i18n::tr(if b.charging { "заряжается" } else if b.plugged { "от сети" } else { "от батареи" });
    let sx = inner.x + tw + 12;
    ui.text_in(PX, R::new(sx, inner.y + 8, (inner.right() - sx).max(0), 18), state, t.text_dim);
    // шкала: клетки 6×6 через 2 px, цвет — акцент (жёлтый, пока мало и не заряжается): число рядом, цвет не единственный признак
    let by = inner.y + ui.f.line(face) + 6;
    let cells = ((inner.w + 2) / 8).max(1);
    let on = ((b.pct as f32 / 100.0) * cells as f32).round() as i32;
    for k in 0..cells {
        ui.cv.fill(R::new(inner.x + k * 8, by, 6, 6), if k < on { if low { color(&t, "warn") } else { accent } } else { t.text_faint.alpha(0.28) });
    }
    let mut y = by + 16;
    if w.size != "s" {
        if let Some(m) = b.mins {
            let when = if m >= 60 { format!("{} {} {} {}", m / 60, crate::i18n::tr("ч"), m % 60, crate::i18n::tr("мин")) } else { format!("{} {}", m, crate::i18n::tr("мин")) };
            ui.text_in(PX, R::new(inner.x, y, inner.w, 18), &format!("{} {}", crate::i18n::tr(if b.charging { "до полной" } else { "осталось" }), when), t.text_dim);
        }
        if let Some(wt) = b.watts {
            ui.text_right(PX, R::new(inner.x, y, inner.w, 18), &format!("{:.1} {}", wt, crate::i18n::tr("Вт")), t.text);
        }
        y += 22;
    }
    if w.size == "l" {
        if let Some(h) = b.health {
            ui.text_in(PX, R::new(inner.x, y, inner.w, 18), &format!("{} {}%", crate::i18n::tr("ёмкость"), h), t.text_faint);
        }
    }
}

/// быстрые действия: плитки-кнопки (замок, ночной свет, кофе, «не беспокоить», питание, настройки); включённые подсвечены
pub(crate) fn draw_quick(ui: &mut Ui, st: &State, w: &Widget, r: R, _c: C) {
    panel(ui, st, w, r);
    let pad = 16;
    let (tw, th, n) = match w.size.as_str() {
        "s" => (56, 48, 3),
        "l" => (72, 60, 6),
        _ => (56, 48, 6),
    };
    let tiles: [(&str, Act, bool); 6] = [
        ("lock", Act::LockNow, false),
        ("moon", Act::NightToggle, st.night.on),
        ("coffee", Act::CaffeineToggle, st.caffeine.on),
        ("bell", Act::Dnd, crate::notif::dnd_on(&st.set)),
        ("power", Act::Power, false),
        ("gear", Act::Settings, st.modal == Some(crate::app::Modal::Settings)),
    ];
    for (i, (icon, act, on)) in tiles.into_iter().take(n).enumerate() {
        let (cx, cy) = ((i % 3) as i32, (i / 3) as i32);
        ui.button(R::new(pad + cx * (tw + 8), pad + cy * (th + 8), tw, th), "", icon, Tone::Plain, on, true, act);
    }
}

/// состояние: тонкие шкалы из клеток — процессор, память, температура, диск; сколько строк — по размеру. Цвет шкалы
/// зеленеет на «норме» и желтеет от 80%, но число всегда рядом, так что цвет не единственный признак
pub(crate) fn vitals_body(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let sy = &st.sys;
    let rows: [(&str, f32, String); 4] = [
        // датчики отдают доли единицы, температуру — в градусах
        ("процессор", sy.cpu * 100.0, format!("{:.0}%", sy.cpu * 100.0)),
        ("память", sy.mem * 100.0, format!("{:.0}%", sy.mem * 100.0)),
        ("температура", sy.temp, format!("{:.0}°", sy.temp)),
        ("диск", sy.disk * 100.0, format!("{:.0}%", sy.disk * 100.0)),
    ];
    // rows by the size set, or by the real height of a custom card: one column of up to four rows, or two columns when the card is wide and low
    let row_min = 32;
    let (n, cols) = if w.cw > 0 && w.ch > 0 {
        let fit = (r.h / row_min).max(1) as usize;
        if fit >= 4 {
            (4, 1)
        } else if r.w >= 300 && fit >= 2 {
            ((2 * fit).min(4), 2)
        } else {
            (fit.clamp(2, 4), 1)
        }
    } else {
        (match w.size.as_str() { "s" => 2, "l" => 4, _ => 3 }, 1)
    };
    let per_col = (n as i32 + cols - 1) / cols;
    let gap = 22;
    let cw = (r.w - (cols - 1) * gap) / cols;
    // a tall card keeps the rows together (56 px at most) in the middle instead of spreading them over the whole height
    let rh = (r.h / per_col).min(56);
    let r = R::new(r.x, r.y + (r.h - rh * per_col) / 2, r.w, rh * per_col);
    let lh = ui.f.line(PX);
    for (i, (name, pct, val)) in rows.iter().take(n).enumerate() {
        let (col, row) = (i as i32 / per_col, i as i32 % per_col);
        let x = r.x + col * (cw + gap);
        // text line and a rounded track under it, the pair centred in the row
        let bar_h = 6;
        let block = lh + 5 + bar_h;
        let y = r.y + row * rh + ((rh - block) / 2).max(0);
        let hot = *pct >= 80.0;
        let vw = ui.w(PX, val);
        ui.text(PX, x + cw - vw, y, val, if hot { color(&t, "warn") } else { t.text_hi });
        ui.text_in(PX, R::new(x, y, (cw - vw - 8).max(0), lh), name, t.text);
        // температура — от 30 до 90 градусов
        let share = if *name == "температура" { ((pct - 30.0) / 60.0).clamp(0.0, 1.0) } else { (pct / 100.0).clamp(0.0, 1.0) };
        let track = R::new(x, y + lh + 5, cw, bar_h);
        ui.cv.rounded(track, bar_h / 2, t.text_faint.alpha(0.26));
        let fw = ((cw as f32 * share).round() as i32).max(if share > 0.0 { bar_h } else { 0 });
        if fw > 0 {
            ui.cv.rounded(R::new(x, track.y, fw, bar_h), bar_h / 2, if hot { color(&t, "warn") } else { c });
        }
    }
}

/// неделя: семь дней подряд, сегодня — акцентной плиткой; сверху месяц и номер недели. Читается одним взглядом, в отличие от
/// месячной сетки, и занимает вдвое меньше места
fn week_body(ui: &mut Ui, st: &State, r: R, c: C, w_small: bool) {
    let t = ui.t;
    let ar = readable(t.red, t.bg, 4.5);
    let now = local_now();
    let today = days_from_civil(now.year, now.mon, now.day);
    let first_col = week_start_col(&st.set.week_start);
    // понедельник = 0: сдвиг сегодняшнего дня от начала недели
    let col_today = ((today + 3).rem_euclid(7) as i32 - first_col).rem_euclid(7);
    let start = today - col_today as i64;
    let head = format!("{} {}", crate::i18n::tr(RU_MON_NOM[now.mon as usize - 1]), now.year);
    ui.text_in(PX, R::new(r.x, r.y, r.w, 18), &head, t.text);
    // номер недели — справа
    let num = format!("№ {}", iso_week(start + 3));
    let nw = ui.w(PX, &num);
    ui.text(PX, r.right() - nw, r.y, &num, t.text_faint);
    let cw = r.w / 7;
    let ch = (r.h - 26).max(36);
    for i in 0..7 {
        let (_, _, d) = civil_from_days(start + i as i64);
        let day = (first_col + i) % 7;
        let b = R::new(r.x + i * cw + 2, r.y + 26, cw - 4, ch);
        let is_today = i == col_today;
        if is_today {
            ui.cv.pxbox(b, &BoxStyle::new(c, t.ember).bevel(true));
        }
        let (lc, nc) = if is_today { (t.on_accent, t.on_accent) } else if is_weekend(day, &st.set.weekend) { (ar, ar.lerp(t.text, 0.4)) } else { (t.text_faint, t.text) };
        ui.text_center(PX, R::new(b.x, b.y + 4, b.w, 16), crate::i18n::tr(["пн", "вт", "ср", "чт", "пт", "сб", "вс"][day as usize]), lc);
        ui.text_center(font::px(if w_small { 24 } else { 32 }), R::new(b.x, b.y + 18, b.w, b.h - 18), &d.to_string(), nc);
    }
}


/// средняя яркость обоев (0..1) под прямоугольником r монитора ow×oh. Картинка обоев ложится на
/// монитор «как обложка» (wall::cover) — тем же пересчётом; берётся сетка ~48×24 точек
pub fn wall_luma(img: &crate::gfx::Img, ow: i32, oh: i32, r: R) -> Option<f32> {
    if img.w <= 0 || img.h <= 0 || r.w <= 0 || r.h <= 0 {
        return None;
    }
    let k = (ow as f32 / img.w as f32).max(oh as f32 / img.h as f32);
    let (offx, offy) = ((ow as f32 - img.w as f32 * k) / 2.0, (oh as f32 - img.h as f32 * k) / 2.0);
    let (sx, sy) = ((r.w / 48).max(1), (r.h / 24).max(1));
    let (mut sum, mut n) = (0.0f32, 0u32);
    for y in (r.y..r.bottom()).step_by(sy as usize) {
        for x in (r.x..r.right()).step_by(sx as usize) {
            let ix = (((x as f32 - offx) / k) as i32).clamp(0, img.w - 1);
            let iy = (((y as f32 - offy) / k) as i32).clamp(0, img.h - 1);
            let p = img.px[(iy * img.w + ix) as usize];
            let (rr, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
            sum += (0.299 * rr as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0;
            n += 1;
        }
    }
    (n > 0).then(|| sum / n as f32)
}

/// the wallpaper under a bare widget is too uneven for either ink: the text colour the contrast pass chose (light on a dark picture, dark on a
/// light one) would fall below 4.5:1 against some of the pixels behind it, so the widget gets a soft plate (the readability guard for widgets).
/// Samples the picture the way `wall_luma` does and compares the ink with the worst of the 5th and 95th percentile of the luminance.
pub fn wall_needs_backing(img: &crate::gfx::Img, ow: i32, oh: i32, r: R, light_wall: bool) -> bool {
    if img.w <= 0 || img.h <= 0 || r.w <= 0 || r.h <= 0 {
        return false;
    }
    let k = (ow as f32 / img.w as f32).max(oh as f32 / img.h as f32);
    let (offx, offy) = ((ow as f32 - img.w as f32 * k) / 2.0, (oh as f32 - img.h as f32 * k) / 2.0);
    let (sx, sy) = ((r.w / 48).max(1), (r.h / 24).max(1));
    let mut lum: Vec<f32> = vec![];
    for y in (r.y..r.bottom()).step_by(sy as usize) {
        for x in (r.x..r.right()).step_by(sx as usize) {
            let ix = (((x as f32 - offx) / k) as i32).clamp(0, img.w - 1);
            let iy = (((y as f32 - offy) / k) as i32).clamp(0, img.h - 1);
            lum.push(luminance(C(0xff000000 | (img.px[(iy * img.w + ix) as usize] & 0x00ffffff))));
        }
    }
    if lum.is_empty() {
        return false;
    }
    lum.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let at = |p: f32| lum[((lum.len() - 1) as f32 * p).round() as usize];
    // the ink is near white on a dark wallpaper and near black on a light one (see `draw`); the pixel closest to the ink's luminance is the worst
    let (ink, worst) = if light_wall { (0.0f32, at(0.05)) } else { (1.0f32, at(0.95)) };
    let ratio = (ink.max(worst) + 0.05) / (ink.min(worst) + 0.05);
    ratio < 4.5
}

/// виджет прямо на обоях: тема под их яркость (светлая — тёмный текст) и тень у букв в
/// противоположный тон. Решает замер App::widget_contrast; с подложкой — тема шелла как есть
pub fn draw(ui: &mut Ui, st: &State, id: u32, sw: i32, sh: i32) {
    let Some(w) = st.set.widgets.iter().find(|x| x.id == id) else { return };
    // a bare widget whose wallpaper would make its text fail gets the frame (plate and padding) by itself
    let backed;
    let w = if !w.frame && st.set.widget_auto_plate && st.widget_back.contains(&id) {
        backed = Widget { frame: true, ..w.clone() };
        &backed
    } else {
        w
    };
    let (saved, bright) = (ui.t, st.widget_bg.get(&id).copied().filter(|_| !w.frame && st.set.widget_contrast));
    if let Some(light) = bright {
        let s = &st.set;
        if light != saved.light {
            ui.t = Theme::new(s.accent_rgb(), s.tint, s.glass, s.lift, s.inner, light);
        }
        ui.cv.text_shade = Some(if light { C(0xffffffff).alpha(0.55) } else { C(0xff000000).alpha(0.6) });
    }
    // на стеклянной подложке подписи и слабый текст светлее (над картинкой обоев тёмная тема даёт им мало контраста)
    if w.frame {
        // the plate lets a fifth of the wallpaper through: the main text keeps its ratio against that, not against the bare theme background
        let leak = ui.t.bg.lerp(crate::bar::worst_backdrop(&ui.t), 1.0 - crate::theme::SCRIM_FLOOR);
        ui.t.text = readable(ui.t.text, leak, 11.0);
        ui.t.text_dim = readable(ui.t.text_dim.lerp(ui.t.text, 0.25), ui.t.bg, 6.5);
        ui.t.text_faint = readable(ui.t.text_faint.lerp(ui.t.text_dim, 0.6), ui.t.bg, 3.2);
    }
    draw_widget(ui, st, w, sw, sh);
    ui.t = saved;
    ui.cv.text_shade = None;
}

// ── виды: каждый рисует себя одной функцией одной сигнатуры (реестр: widgetkind.rs) ──

pub(crate) fn draw_clock(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    panel(ui, st, w, r);
    // у часов несколько дизайнов (clockdesign.rs); пусто — классический, ниже
    match w.design.as_str() {
        "washi" => return crate::clockdesign::washi(ui, w, r, c),
        "editorial" => return crate::clockdesign::editorial(ui, w, r, c),
        "koku" => return crate::clockdesign::koku(ui, w, r, c),
        "bigdate" => return crate::widgetdesign::bigdate(ui, st, w, r, c),
        "slab" => return crate::widgetdesign::slab(ui, st, w, r, c),
        "hud" => return crate::widgetdesign::hud(ui, st, w, r, c),
        "ring" => return crate::widgetdesign::ring_clock(ui, st, w, r, c),
        "terminal" => return crate::widgetdesign::terminal(ui, st, w, r, c),
        "wasteland" => return crate::widgetmore::wasteland(ui, w, r, c),
        _ => {}
    }
    if w.cw > 0 && w.ch > 0 {
        return crate::widgetfit::clock(ui, w, r, c);
    }
    let tm = local_now();
    let big = match w.size.as_str() {
        "s" => 48,
        "l" => 96,
        _ => 64,
    };
    let face = font::px(big);
    let pad = if w.frame { 14 } else { 4 };
    let mut x = pad;
    let y = pad;
    x += ui.text(face, x, y, &crate::clock::hour_text(&tm), t.text);
    let colon = if w.seconds && tm.sec % 2 == 1 { t.dim } else { c };
    x += ui.text(face, x, y, ":", colon);
    x += ui.text(face, x, y, &format!("{:02}", tm.min), t.text);
    // AM/PM — мелко у верхнего края цифр, как рядом с часами на телефоне
    if let Some(p) = crate::clock::ampm(&tm) {
        ui.text(PX, x + 6, y + 6, p, t.text_dim);
    }
    let mut yy = y + ui.f.line(face) + 6;
    if w.date {
        let s = neri_px::i18n::long_date(crate::i18n::tr(RU_DAY_FULL[tm.wday as usize]), tm.day as u32, (tm.mon - 1) as usize, crate::i18n::tr(RU_MON[(tm.mon - 1) as usize]));
        ui.text(PX, pad, yy, &s, t.text_dim);
        yy += 24;
    }
    if w.seconds {
        // секунды: 12 клеток по 5 секунд
        let cw = ((r.w - 2 * pad) / 12 - 2).clamp(6, 22);
        for i in 0..12 {
            let on = i < (tm.sec / 5) as i32 + 1;
            ui.cv.fill(R::new(pad + i * (cw + 2), yy, cw, 4), if on { c } else { t.border.fade(0.7) });
        }
    }
}

pub(crate) fn draw_graph(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let phase = st.sys_phase();
    panel(ui, st, w, r);
    let (ser, full) = st.sys.series(&w.source);
    let data: Vec<f32> = ser.tail(160).iter().map(|v| v / full).collect();
    let (label, val) = match w.source.as_str() {
        "ram" => ("память", crate::tf!("{:.0}%  {:.1}/{:.0} ГБ", "{:.0}%  {:.1}/{:.0} GB", "{:.0}%  {:.1}/{:.0} GB", st.sys.mem * 100.0, st.sys.mem_used, st.sys.mem_total)),
        "temp" => ("температура", format!("{:.0}°C", st.sys.temp)),
        "gpu" if st.sys.gpu_sleep => ("видеокарта", "сон".into()),
        "gpu" => ("видеокарта", format!("{:.0}°C  {:.0}%", st.sys.gpu_temp, st.sys.gpu_load * 100.0)),
        _ => ("процессор", format!("{:.0}%", st.sys.cpu * 100.0)),
    };
    let pad = if w.frame { 10 } else { 2 };
    let mut gy = pad;
    if w.label {
        ui.cv.icon(match w.source.as_str() {
            "ram" => "ram",
            "temp" | "gpu" => "temp",
            _ => "cpu",
        }, pad, pad + 1, 2, c);
        ui.text_in(PX, R::new(pad + 20, pad, r.w / 2, 18), label, t.text_dim);
        ui.text_right(PX, R::new(pad, pad, r.w - 2 * pad, 18), &val, t.text);
        gy += 24;
    }
    let gr = R::new(pad, gy, r.w - 2 * pad, r.h - gy - pad);
    // шкала: тонкие линии на верху (максимум шкалы) и на половине, под столбцами; без них высота столбца ничего не значит
    if gr.h >= 56 {
        ui.cv.fill(R::new(gr.x, gr.y, gr.w, 1), t.text_faint.alpha(0.6));
        ui.cv.fill(R::new(gr.x, gr.y + gr.h / 2, gr.w, 1), t.text_faint.alpha(0.3));
    }
    graph(ui, gr, &data, &w.style, &w.anim, phase, c, None);
    if w.anim != "none" {
        ui.anim = false;
    }
}

pub(crate) fn draw_net(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let t = ui.t;
    let phase = st.sys_phase();
    panel(ui, st, w, r);
    let full = st.sys.h_rx.max().max(st.sys.h_tx.max()).max(64.0 * 1024.0);
    let rx: Vec<f32> = st.sys.h_rx.tail(160).iter().map(|v| v / full).collect();
    let tx: Vec<f32> = st.sys.h_tx.tail(160).iter().map(|v| v / full).collect();
    let pad = if w.frame { 10 } else { 2 };
    let mut gy = pad;
    if w.label {
        ui.cv.icon("net", pad, pad + 1, 2, c);
        let s = crate::tf!("↓{}/с", "↓{}/s", "↓{}/s", crate::sys::rate(st.sys.rx));
        let s2 = crate::tf!("↑{}/с", "↑{}/s", "↑{}/s", crate::sys::rate(st.sys.tx));
        let w1 = ui.text_in(PX, R::new(pad + 20, pad, 120, 18), &s, c);
        ui.text_in(PX, R::new(pad + 32 + w1, pad, 120, 18), &s2, t.text_dim);
        ui.text_right(PX, R::new(pad, pad, r.w - 2 * pad, 18), &st.sys.iface, t.text_faint);
        gy += 24;
    }
    graph(ui, R::new(pad, gy, r.w - 2 * pad, r.h - gy - pad), &rx, &w.style, &w.anim, phase, c, Some((&tx, t.text_dim)));
}

pub(crate) fn draw_media(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    panel(ui, st, w, r);
    media_card_t(ui, st, R::new(10, 10, r.w - 20, r.h - 20), &w.style, c, w.label, true, true);
}

pub(crate) fn draw_cal(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    panel(ui, st, w, r);
    if w.design == "washi" {
        return crate::caldesign::washi(ui, st, w, r, c);
    }
    if w.design == "boxed" {
        return crate::widgetdesign::cal_boxed(ui, st, w, r, c);
    }
    let pad = if w.frame { 12 } else { 2 };
    calendar(ui, st, R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad), 0, c, false);
}

pub(crate) fn draw_weather(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    panel(ui, st, w, r);
    let pad = if w.frame { 12 } else { 4 };
    let inner = R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad);
    if w.design == "big" {
        crate::widgetdesign::weather_big(ui, st, w, inner, c);
    } else {
        weather(ui, st, w, inner, c);
    }
}

pub(crate) fn draw_bt(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    panel(ui, st, w, r);
    let pad = if w.frame { 12 } else { 4 };
    bt(ui, st, w, R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad), c);
}

pub(crate) fn draw_script(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    panel(ui, st, w, r);
    let pad = if w.frame { 12 } else { 4 };
    script(ui, st, w, R::new(pad, pad, r.w - 2 * pad, r.h - 2 * pad), c);
}

pub(crate) fn draw_sky(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    card(ui, st, w, r, c);
    // every size is laid out by the real sides of the card (the size set only picks the sides)
    crate::widgetfit::sky(ui, st, r, c);
}

pub(crate) fn draw_vitals(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    card(ui, st, w, r, c);
    // a low custom card keeps less air around the rows
    let pad = if w.cw > 0 && r.h < 120 { 12 } else { 18 };
    let inner = R::new(pad, pad - 2, r.w - 2 * pad, r.h - 2 * pad + 2);
    match w.design.as_str() {
        "rings" => crate::widgetdesign::rings(ui, st, w, inner, c),
        "lines" => crate::widgetdesign::lines(ui, st, w, inner, c),
        _ => vitals_body(ui, st, w, inner, c),
    }
}

pub(crate) fn draw_week(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    card(ui, st, w, r, c);
    let pad = 18;
    let inner = R::new(pad, pad - 2, r.w - 2 * pad, r.h - 2 * pad + 2);
    week_body(ui, st, inner, c, w.size == "s");
}

/// нарисовать часть виджета другим шрифтом (семейство ищется один раз и кэшируется): тонкие иероглифы и жирные цифры одного дизайна
pub(crate) fn with_family<R>(ui: &mut Ui, family: &str, f: impl FnOnce(&mut Ui) -> R) -> R {
    let mut own = widget_fonts(family);
    let p: *mut neri_px::font::Fonts = &mut *own;
    let old: *mut neri_px::font::Fonts = &mut *ui.f;
    // Box живёт до конца функции; прежний шрифт возвращается на место до выхода
    // SAFETY: `p` points into a Box<Fonts> owned by this function, alive until it returns; `old` (the previous font set) is put back before it returns, so no reference outlives its owner. UI thread only.
    ui.f = unsafe { &mut *p };
    let r = f(ui);
    // SAFETY: `old` is the pointer taken from `ui.f` before the swap; its owner outlives this function.
    ui.f = unsafe { &mut *old };
    return_widget_fonts(family, own);
    r
}

/// виды, которые сами заполняют карточку любого размера (графики, календарь, скрипт): их не масштабируют
fn fills_card(w: &Widget) -> bool {
    // the classic looks of the clock, vitals and sky lay themselves out by the real sides (widgetfit.rs); other designs are still scaled
    let classic = w.design.is_empty() || w.design == "classic";
    match w.kind.as_str() {
        "graph" | "net" | "cal" | "script" | "quote" | "media" | "weather" => true,
        // the lines take any rectangle; the rings and the clock designs keep their set layouts and are scaled
        "vitals" => classic || w.design == "lines",
        "clock" | "sky" => classic,
        _ => false,
    }
}

/// виджет со своим размером карточки: содержимое рисуется в буфер в размере ближайшего набора (тот, которому нужно наименьшее масштабирование),
/// затем плавно масштабируется равномерно на карточку и ставится по центру; подложка — у самой карточки, чётко. Зоны нажатия переносятся
/// вместе с картинкой. Так любое сочетание сторон даёт пропорциональный виджет, а не уголок содержимого в большой пустой карточке
fn draw_scaled(ui: &mut Ui, st: &State, w: &Widget, r: R, c: C) {
    let Some(k) = crate::widgetkind::get(&w.kind) else { return };
    // набор по ширине карточки: самый большой, чья ширина не больше карточки (с допуском 8 %); все меньше — наименьший
    let mut idx = 0;
    for (i, (pw, _)) in k.sizes.iter().enumerate() {
        if (*pw as f32) <= r.w as f32 * 1.08 {
            idx = i;
        }
    }
    let (pw, ph) = (k.sizes[idx].0, k.sizes[idx].1 + RISE);
    panel(ui, st, w, r);
    let mut tmp = vec![0u32; (pw * ph) as usize];
    // буфер живёт до конца функции; холст на нём подменяет холст окна на время рисования и возвращается на место
    // SAFETY: `tmp` is a buffer owned by this function; the canvas on it replaces the window's canvas only while drawing and is dropped before `tmp`.
    let slice: &mut [u32] = unsafe { std::slice::from_raw_parts_mut(tmp.as_mut_ptr(), tmp.len()) };
    let mut small = neri_px::gfx::Canvas::new(slice, pw, ph);
    small.shade = ui.cv.shade;
    small.text_shade = ui.cv.text_shade;
    let saved = std::mem::replace(&mut ui.cv, small);
    let z0 = ui.zones.len();
    NO_PANEL.with(|n| n.set(true));
    let mut w2 = w.clone();
    w2.size = ["s", "m", "l"][idx].into();
    (w2.cw, w2.ch) = (0, 0);
    (k.draw)(ui, st, &w2, R::new(0, 0, pw, ph), c);
    NO_PANEL.with(|n| n.set(false));
    drop(std::mem::replace(&mut ui.cv, saved));
    // где в буфере лежит само содержимое по высоте: у дизайнов под ним запас пустого места, который после растяжения оставил бы содержимое
    // в верхней части карточки. По ширине берётся вся ширина набора — иначе по минутам плясало бы число цифр
    let row_used = |y: i32| tmp[(y * pw) as usize..((y + 1) * pw) as usize].iter().any(|p| p >> 24 != 0);
    let (top, bot) = ((0..ph).find(|y| row_used(*y)), (0..ph).rev().find(|y| row_used(*y)));
    let (top, bh) = match (top, bot) {
        (Some(a), Some(b)) => (a, (b - a + 1).max(1)),
        _ => (0, ph),
    };
    // масштаб: по ширине набора и по высоте содержимого с полем 10; не мельче 0,5 и не крупнее 3. От 2 — целым множителем «ближайшим соседом»
    // (плавное увеличение размывало пиксельный текст), остаток карточки пуст; иначе — плавно
    let vpad = 10;
    let fit = (r.w as f32 / pw as f32).min(r.h as f32 / (bh + 2 * vpad) as f32).clamp(0.5, 3.0);
    let crisp = fit >= 2.0;
    let s = if crisp { fit.floor() } else { fit };
    let (dw, dh) = ((pw as f32 * s).round() as i32, (ph as f32 * s).round() as i32);
    let ox = r.x + (r.w - dw) / 2;
    let oy = r.y + ((r.h as f32 - bh as f32 * s) / 2.0).round() as i32 - (top as f32 * s).round() as i32;
    // зоны: из координат буфера в координаты окна, тем же масштабом
    let (bx, by) = (ui.cv.ox + ox, ui.cv.oy + oy);
    for z in ui.zones[z0..].iter_mut() {
        let (x0, y0) = (bx + (z.r.x as f32 * s).round() as i32, by + (z.r.y as f32 * s).round() as i32);
        let (x1, y1) = (bx + (z.r.right() as f32 * s).round() as i32, by + (z.r.bottom() as f32 * s).round() as i32);
        z.r = R::new(x0, y0, (x1 - x0).max(1), (y1 - y0).max(1));
    }
    if crisp {
        let img = neri_px::gfx::Img { w: pw, h: ph, px: tmp };
        ui.cv.image_scaled(&img, R::new(ox, oy, dw, dh), 1.0);
    } else {
        ui.cv.image_smooth(&tmp, pw, ph, R::new(ox, oy, dw, dh));
    }
}

// шрифты семейства для виджета: собираются один раз и ходят туда-обратно (на время рисования виджет забирает их, потом возвращает)
thread_local! {
    static WIDGET_FONTS: std::cell::RefCell<std::collections::HashMap<String, Box<neri_px::font::Fonts>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

pub(crate) fn widget_fonts(family: &str) -> Box<neri_px::font::Fonts> {
    WIDGET_FONTS.with(|m| m.borrow_mut().remove(family)).unwrap_or_else(|| Box::new(neri_px::font::Fonts::with(family)))
}

pub(crate) fn return_widget_fonts(family: &str, f: Box<neri_px::font::Fonts>) {
    WIDGET_FONTS.with(|m| m.borrow_mut().insert(family.to_string(), f));
}

fn draw_widget(ui: &mut Ui, st: &State, w: &Widget, sw: i32, sh: i32) {
    let id = w.id;
    let t = ui.t;
    // карточка стоит в окне со смещением MARGIN: слева и справа остаётся место под тень
    ui.cv.ox += MARGIN;
    let r = R::new(0, 0, sw - 2 * MARGIN, sh - MARGIN);
    let c = color(&t, &w.color);
    // вне режима расстановки виджет тоже живой: правая кнопка — меню, тяни — и он переедет (позиция запишется при отпускании).
    // Зона кладётся первой: зоны содержимого (щелчок скрипта, перемотка, стрелки календаря) лежат выше и работают как раньше
    if !st.editing {
        ui.zone(r, Act::WDrag(id), Cur::Default);
    }
    // свои цвет текста, шрифт и формат часов виджета: действуют только на время его рисования
    let saved_t = ui.t;
    let saved_h12 = neri_px::time::hour12();
    if let Some(v) = neri_px::theme::parse_hex(&w.ink).filter(|_| !w.ink.is_empty()) {
        let ink = C::hex(v);
        ui.t.text = ink;
        ui.t.text_hi = ink;
        ui.t.text_dim = ink.lerp(saved_t.bg, 0.35);
        ui.t.text_faint = ink.lerp(saved_t.bg, 0.55);
    }
    if matches!(w.hours.as_str(), "12" | "24") {
        neri_px::time::set_hour12(w.hours == "12");
    }
    // японские дизайны: иероглифы гладким Noto Sans CJK, а не пиксельным шрифтом (у часов своя пара шрифтов)
    let fam: &str = if !w.font.is_empty() {
        &w.font
    } else if w.design == "washi" && w.kind != "clock" && crate::widgetchrome::native(&w.kind, "washi") {
        "Noto Sans CJK JP"
    } else {
        crate::widgetchrome::family(&w.kind, &w.design)
    };
    let mut own_fonts = if fam.is_empty() { None } else { Some(widget_fonts(fam)) };
    let saved_f: Option<*mut neri_px::font::Fonts> = own_fonts.as_mut().map(|f| {
        let p: *mut neri_px::font::Fonts = &mut **f;
        let old: *mut neri_px::font::Fonts = &mut *ui.f;
        // шрифт на время рисования этого виджета: Fonts лежит в Box, который живёт до конца функции
        // SAFETY: `p` points into the Box<Fonts> of this widget, alive until the end of the function; the old set is restored below.
        ui.f = unsafe { &mut *p };
        old
    });
    // the pointer lifts a card that has nothing to click inside by up to two pixels (the plate stays, the content rises)
    let lift = if matches!(w.kind.as_str(), "media" | "bt" | "quick" | "script" | "note") { 0 } else { crate::widgetdesign::hover_lift(ui, st, id, r) };
    ui.cv.oy -= lift;
    if let Some(k) = crate::widgetkind::get(&w.kind) {
        if w.cw > 0 && w.ch > 0 && !fills_card(w) {
            // свой размер: содержимое масштабируется на карточку целиком (draw_scaled)
            draw_scaled(ui, st, w, r, c);
        } else if w.cw > 0 && w.ch > 0 {
            // графики, календарь, скрипт заполняют любой прямоугольник сами: ближайший класс размера, раскладка по настоящим сторонам
            let mut w2 = w.clone();
            w2.size = size_class(w).into();
            (k.draw)(ui, st, &w2, r, c);
        } else {
            (k.draw)(ui, st, w, r, c);
        }
    }

    // the universal designs: the chrome over the finished drawing (kinds that draw their design themselves are left alone)
    crate::widgetchrome::decorate(ui, w, r, c);
    ui.cv.oy += lift;
    if let Some(old) = saved_f {
        // SAFETY: `old` is the pointer taken from `ui.f` before the swap; its owner outlives this function.
        ui.f = unsafe { &mut *old };
    }
    if let Some(f) = own_fonts {
        return_widget_fonts(&w.font, f);
    }
    neri_px::time::set_hour12(saved_h12);
    ui.t = saved_t;

    // режим расстановки: рамка, весь виджет — ручка; ПКМ — настройки. In the Orbit look the frame and the handles fade in over the panel
    // token when arranging starts and out when it ends (the shared follower), the handles growing from half their size
    let edit_k = if crate::orbitkit::on(st) {
        let m = crate::orbitkit::motion(st, "widgets", neri_px::motion::Group::Panel);
        crate::listfx::glide(
            (crate::listfx::ns::EDIT, id as i32),
            if st.editing { 1.0 } else { 0.0 },
            &m,
            neri_px::motion::Group::Panel,
            &mut ui.anim,
        )
    } else if st.editing {
        1.0
    } else {
        0.0
    };
    if st.editing || edit_k > 0.0 {
        let (was_op, z_edit) = (ui.cv.opacity, ui.zones.len());
        ui.cv.opacity = was_op * edit_k.clamp(0.0, 1.0);
        ui.cv.fill(r, t.red.fade(0.08));
        ui.cv.outline(r, t.red, 2);
        // имя и размер карточки: «часы · 300 × 150»
        let (vw, vh) = (sw - 2 * MARGIN, sh - MARGIN);
        let label = format!("{} · {vw} × {vh}", crate::i18n::tr(crate::widgetkind::name(&w.kind)));
        let tw = ui.f.width(PX, &label) + 16;
        let tag = R::new(r.x + 16, r.y + 2, tw, 22);
        ui.cv.fill(tag, t.red);
        ui.text_in(PX, R::new(tag.x + 8, tag.y, tag.w, tag.h), &label, t.on_accent);
        ui.zone(r, Act::WDrag(id), Cur::Grab);
        ui.button(R::new(r.right() - 28, r.y + 4, 24, 22), "", "gear", Tone::Primary, false, true, Act::WMenu(id));
        // восемь ручек размера — тонированные квадраты по углам и серединам сторон: тянешь любую, карточка становится любым прямоугольником
        // (сетка 8 px, Shift — свободно); левая и верхняя ручки двигают и сам виджет
        let hs = (12.0 * (0.5 + 0.5 * edit_k.clamp(0.0, 1.0))).round() as i32;
        let (cx, cy) = (r.x + r.w / 2 - hs / 2, r.y + r.h / 2 - hs / 2);
        let handles = [
            (R::new(r.x, r.y, hs, hs), 5u8),
            (R::new(cx, r.y, hs, hs), 4),
            (R::new(r.right() - hs, r.y, hs, hs), 6),
            (R::new(r.x, cy, hs, hs), 1),
            (R::new(r.right() - hs, cy, hs, hs), 2),
            (R::new(r.x, r.bottom() - hs, hs, hs), 9),
            (R::new(cx, r.bottom() - hs, hs, hs), 8),
            (R::new(r.right() - hs, r.bottom() - hs, hs, hs), 10),
        ];
        for (g, mask) in handles {
            ui.cv.fill(g, t.red.alpha(0.92));
            ui.cv.outline(g, t.on_accent, 1);
            ui.zone(g, Act::WResize(id, mask), Cur::Grab);
        }
        ui.cv.opacity = was_op;
        if !st.editing {
            // fading out: nothing of it takes a click any more
            ui.zones.truncate(z_edit);
        }
    }
    ui.cv.ox -= MARGIN;
}

/// карточка музыки: обложка, трек, полоса, кнопки, эквалайзер
/// плеер: обложка (show_art; без неё строки начинаются от края), название, исполнитель, кнопки,
/// полоса позиции и под ними эквалайзер стилем style ("off" — без него)
#[allow(clippy::too_many_arguments)]
/// `m:ss` (or `h:mm:ss`) of a position in seconds
pub(crate) fn mmss(sec: f64) -> String {
    let s = sec.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

pub fn media_card(ui: &mut Ui, st: &State, r: R, style: &str, c: C, label: bool, show_art: bool) {
    media_card_t(ui, st, r, style, c, label, show_art, false)
}

/// the media card; `times`: elapsed and total time at the ends of the position bar (the popups have their own time row)
#[allow(clippy::too_many_arguments)]
pub fn media_card_t(ui: &mut Ui, st: &State, r: R, style: &str, c: C, label: bool, show_art: bool, times: bool) {
    let t = ui.t;
    let m = &st.media;
    if m.title.is_empty() {
        // empty: the shared empty state above the idle visualiser line
        let room = if style != "off" { r.h - 28 } else { r.h };
        empty_state(ui, R::new(r.x, r.y, r.w, room), "music", "тишина — ничего не играет", "", c);
        if style != "off" {
            viz(ui, R::new(r.x, r.bottom() - 24, r.w, 24), &[], style, t.border, true);
        }
        return;
    }
    let art = st.art.get(&m.art).cloned().flatten();
    // a tall card (a custom size): the big cover, the track beside it, the controls under both (widgetfit.rs)
    if times && show_art && r.h >= 150 {
        return crate::widgetfit::media_tall(ui, st, r, style, c, times, art.as_deref());
    }
    // the cover is at least as high as the text block (title, artist, buttons), so a low card does not lay the rows over each other
    let side = if r.h >= 62 { (r.h - 30).clamp(62, 64) } else { (r.h - 30).clamp(32, 64) };
    let mut x = r.x;
    if show_art {
        let a = R::new(r.x, r.y, side, side);
        match &art {
            Some(img) => {
                ui.cv.image_scaled(img, a, 1.0);
                ui.cv.outline(a, t.border, 1);
            }
            None => {
                // no cover: a tile of the accent with the note, not a dark box with a dim pixel glyph
                ui.cv.fill(a, t.surface.lerp(c, 0.16));
                ui.cv.outline(a, c.alpha(0.35), 1);
                let g = ((side * 5 / 11) & !1).max(16);
                ui.cv.icon_px("music", a.x + (a.w - g) / 2, a.y + (a.h - g) / 2, g, c);
            }
        }
        x += side + 10;
    }
    let tw = r.right() - x;
    // hierarchy: the title one step larger and bright, the artist a step quieter
    let tf = font::px(16);
    let tl = ui.f.line(tf);
    ui.cv.text_in(ui.f, tf, R::new(x, r.y, tw, tl), &m.title, t.text_hi);
    if label || !m.artist.is_empty() {
        // the artist in the body ink (not the dim one: the dim role fell under 4.5:1 on a busy wallpaper), the title brighter above it
        ui.text_in(PX, R::new(x, r.y + tl + 1, tw, 18), if m.artist.is_empty() { &m.player } else { &m.artist }, t.text);
    }
    // кнопки
    let by = r.y + side - 22;
    ui.button(R::new(x, by, 26, 22), "", "prev", Tone::Ghost, false, true, Act::MediaPrev);
    ui.button(R::new(x + 30, by, 30, 22), "", if m.playing() { "pause" } else { "play" }, Tone::Primary, false, true, Act::MediaPlay);
    ui.button(R::new(x + 64, by, 26, 22), "", "next", Tone::Ghost, false, true, Act::MediaNext);
    // полоса позиции: щёлкнуть или потянуть — перемотка (пока тянут, бегунок там, где курсор)
    if m.length > 0.0 {
        let mut px0 = x + 100;
        let mut pw = r.right() - px0;
        // elapsed and total time at the ends of the bar when there is room
        if times && pw > 150 {
            let (a, b) = (mmss(m.now_pos()), mmss(m.length));
            let (wa, wb) = (ui.f.width(PX, &a), ui.f.width(PX, &b));
            ui.cv.text_in(ui.f, PX, R::new(px0, by, wa, 22), &a, t.text);
            ui.cv.text_in(ui.f, PX, R::new(r.right() - wb, by, wb, 22), &b, t.text);
            px0 += wa + 8;
            pw = r.right() - wb - 8 - px0;
        }
        if pw > 40 {
            let k = st.seek.unwrap_or((m.now_pos() / m.length) as f32).clamp(0.0, 1.0);
            let zr = R::new(px0, by, pw, 22);
            let hov = ui.hover(zr) || st.seek.is_some();
            ui.cv.fill(R::new(px0, by + 10, pw, 2), if hov { t.text_faint } else { t.border });
            ui.cv.fill(R::new(px0, by + 10, (pw as f32 * k) as i32, 2), c);
            ui.cv.fill(R::new(px0 + (pw as f32 * k) as i32 - 2, by + if hov { 7 } else { 8 }, 4, if hov { 8 } else { 6 }), t.ember);
            ui.zone(zr, Act::MediaSeek, Cur::Pointer);
            if m.playing() {
                ui.anim = false;
            }
        }
    }
    let vy = r.y + side + 6;
    if style != "off" && r.bottom() - vy >= 8 {
        viz(ui, R::new(r.x, vy, r.w, r.bottom() - vy), &st.viz, style, c, st.viz.is_empty() || !m.playing());
    }
}

thread_local! {
    /// the caller shows the Hijri date next to the calendar already (the popup): the month label is left out of the header
    pub static HIJRI_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// месяц сеткой: сегодня — в акценте, выходные — тусклее
pub fn calendar(ui: &mut Ui, st: &State, r: R, month_shift: i32, c: C, nav: bool) {
    let t = ui.t;
    let ar = if crate::popkit::on(st) { crate::popkit::safe(ui, st, t.red) } else { readable(t.red, t.bg, 4.5) };
    let now = local_now();
    let mut y = now.year;
    let mut m = now.mon as i32 - 1 + month_shift;
    y += m.div_euclid(12);
    m = m.rem_euclid(12);
    let title = format!("{} {}", crate::i18n::tr(RU_MON_NOM[m as usize]), y);
    let head = R::new(r.x, r.y, r.w, 22);
    // the Orbit look: the month that arrives slides in from the side the person is going to and fades up (the shared page motion, tab group)
    let page = if nav && crate::orbitkit::on(st) {
        let m = crate::orbitkit::motion(st, "popups", neri_px::motion::Group::Tab);
        crate::listfx::page_dir(&m, crate::listfx::key_of("cal-month"), month_shift as i64, neri_px::motion::Group::Tab, &mut ui.anim)
    } else {
        None
    };
    let (pdx, palpha) = page.map_or((0, 1.0), |f| (f.dx.round() as i32, f.alpha));
    if nav {
        ui.button(R::new(head.x, head.y, 24, 22), "", "left", Tone::Ghost, false, true, Act::CalMonth(-1));
        ui.button(R::new(head.right() - 24, head.y, 24, 22), "", "right", Tone::Ghost, false, true, Act::CalMonth(1));
        let was = ui.cv.opacity;
        ui.cv.opacity = was * palpha;
        ui.cv.push_clip(R::new(head.x + 24, head.y, head.w - 48, head.h));
        let tc = if month_shift == 0 { t.text } else { c };
        // the Hijri month beside the title when the setting is on (it was only in the old popup: the bar's calendar page never showed it)
        if st.set.hijri && !HIJRI_SHOWN.with(|h| h.get()) {
            // this month: today's date with the day ("14 Rajab 1448 AH"); another month: its month and year
            let ar = crate::i18n::code() == "ar";
            let hj = if month_shift == 0 { crate::hijri::text(days_from_civil(now.year, now.mon as u32, now.day as u32), ar) } else { crate::hijri::month_year(days_from_civil(y, m as u32 + 1, 15), ar) };
            let tw = ui.w(PX, &title);
            let hw = (head.w - 48 - tw - 18).max(0);
            let hs = ui.f.elide(font::px(12), &hj, hw);
            let all = tw + 12 + ui.w(font::px(12), &hs);
            let x0 = head.x + (head.w - all) / 2;
            ui.text_in(PX, R::new(x0 + pdx, head.y, tw + 4, head.h), &title, tc);
            if hw > 40 {
                ui.text_in(font::px(12), R::new(x0 + tw + 12 + pdx, head.y + 2, hw, head.h), &hs, t.text_faint);
            }
        } else {
            ui.text_center(PX, R::new(head.x + pdx, head.y, head.w, head.h), &title, tc);
        }
        ui.cv.pop_clip();
        ui.cv.opacity = was;
        ui.zone(R::new(head.x + 30, head.y, head.w - 60, head.h), Act::CalMonth(0), Cur::Pointer);
    } else {
        ui.text_in(PX, head, &title, t.text);
    }
    let grid_was = ui.cv.opacity;
    let grid_clip = R::new(r.x, r.y + 24, r.w, r.h - 24);
    ui.cv.opacity = grid_was * palpha;
    if page.is_some() {
        ui.cv.push_clip(grid_clip);
    }
    let r = R::new(r.x + pdx, r.y, r.w, r.h);
    // слева — колонка номеров недель, если включена
    let wn = if st.set.week_numbers { 26 } else { 0 };
    let r = R::new(r.x + wn, r.y, r.w - wn, r.h);
    let cw = r.w / 7;
    // первый столбец — день недели `first_col` (0 = пн … 6 = вс), выходные красим по самому дню
    let first_col = week_start_col(&st.set.week_start);
    for i in 0..7 {
        let day = (first_col + i) % 7;
        ui.text_center(PX, R::new(r.x + i * cw, r.y + 26, cw, 18), ["пн", "вт", "ср", "чт", "пт", "сб", "вс"][day as usize], if is_weekend(day, &st.set.weekend) { ar } else { t.text_dim });
    }
    // первый день месяца
    let first = days_from_civil(y, m as u32 + 1, 1);
    let wd = ((first + 3).rem_euclid(7) as i32 - first_col).rem_euclid(7); // столбец первого числа
    let dim = days_in_month(y, m as u32 + 1);
    let gy = r.y + 48;
    // виджет растягивает строки на фактическое число недель месяца (раньше всегда на шесть: внизу оставалась пустая полоса); окно с листанием
    // месяцев держит шесть строк, чтобы высота не прыгала при смене месяца
    let rows = if nav { 6 } else { ((wd + dim as i32 + 6) / 7).clamp(4, 6) };
    let ch = ((r.h - 50) / rows).max(16);
    if wn > 0 {
        ui.text_center(PX, R::new(r.x - wn, r.y + 26, wn, 18), "№", t.text_faint);
        for row in 0..rows {
            // неделя строки — по любому её дню: iso_week сама берёт четверг этой недели
            let d0 = first + (row * 7 - wd) as i64;
            if row * 7 - wd < dim as i32 {
                ui.text_center(PX, R::new(r.x - wn, gy + row * ch, wn, ch - 2), &iso_week(d0 + 3).to_string(), t.text_faint);
            }
        }
    }
    for d in 1..=dim as i32 {
        let cell = d - 1 + wd;
        let (cx, cy) = (r.x + (cell % 7) * cw, gy + (cell / 7) * ch);
        let rr = R::new(cx + 1, cy, cw - 2, ch - 2);
        let today = month_shift == 0 && d == now.day as i32;
        if today {
            if ui.flat() {
                // a true circle (the cell is wider than tall: a stretched pill is an oval, not a today mark), centred on the cell
                let mut d = rr.w.min(rr.h);
                if (((rr.w - d) % 2 != 0 && (rr.h - d) % 2 == 0) || ((rr.h - d) % 2 != 0 && (rr.w - d) % 2 == 0)) && d > 2 {
                    d -= 1;
                }
                let disc = R::new(rr.x + (rr.w - d) / 2, rr.y + (rr.h - d) / 2, d, d);
                ui.cv.plate(disc, d / 2, &neri_px::shape::Coat::fill(c).with_border(t.ember, 1));
            } else {
                ui.cv.pxbox(rr, &BoxStyle::new(c, t.ember).bevel(true));
            }
        }
        let col = if today { t.on_accent } else if is_weekend((first_col + cell % 7) % 7, &st.set.weekend) { ar.lerp(t.text, 0.4) } else { t.text };
        ui.text_center(PX, rr, &d.to_string(), col);
    }
    if page.is_some() {
        ui.cv.pop_clip();
    }
    ui.cv.opacity = grid_was;
}

/// выходной ли день (0 = пн … 6 = вс) при настройке weekend: «satsun» — сб и вс, «frisat» — пт и сб
pub fn is_weekend(day: i32, s: &str) -> bool {
    match s {
        "frisat" => day == 4 || day == 5,
        _ => day >= 5,
    }
}

/// столбец, с которого начинается неделя: 0 = пн, 6 = вс, 5 = сб
pub fn week_start_col(s: &str) -> i32 {
    match s {
        "sun" => 6,
        "sat" => 5,
        _ => 0,
    }
}

pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// номер недели ISO 8601 для дня `days` (с 1970-01-01, любой день недели): по четвергу этой недели
pub fn iso_week(days: i64) -> u32 {
    // 1970-01-01 — четверг; (days + 3) % 7 — номер дня недели от понедельника
    let thursday = days - (days + 3).rem_euclid(7) + 3;
    let (y, _, _) = civil_from_days(thursday);
    let jan1 = days_from_civil(y, 1, 1);
    ((thursday - jan1) / 7 + 1) as u32
}

/// гражданская дата по числу дней с 1970-01-01 (обратное к days_from_civil)
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    ((yoe + era * 400 + if m <= 2 { 1 } else { 0 }) as i32, m as u32, d)
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// ширина панели расстановки
pub const EDITBAR_W: i32 = 780;

pub fn draw_editbar(ui: &mut Ui, st: &State, w: i32, _h: i32) {
    let t = ui.t;
    let r = R::new(0, 0, w - 4, 40);
    ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), t.red).shadow(4));
    ui.zone(r, Act::Block, Cur::Default);
    ui.cv.icon("grid", 12, 13, 2, t.red);
    let mut x = r.right() - 6;
    // расстановка бара — «готово» и «сохранить дизайн бара»; расстановка виджетов — «готово» и «виджеты» (настройки)
    let mut buttons: Vec<(&str, &str, Act, Tone)> = vec![("готово", "check", Act::EditDone, Tone::Primary)];
    if st.bar_editing {
        buttons.push(("сохранить дизайн бара", "plus", Act::SBarSave, Tone::Plain));
    } else {
        buttons.push(("виджеты", "gear", Act::SEdit, Tone::Plain));
    }
    for (label, icon, act, tone) in buttons {
        let bw = ui.w(PX, label) + 34;
        x -= bw;
        ui.button(R::new(x, 8, bw, 24), label, icon, tone, false, true, act);
        x -= 6;
    }
    let hint = if st.bar_editing { "тащи модули по бару; Shift — свободно" } else { "тащи: липнет к сетке и соседям, Shift — свободно" };
    ui.text_in(PX, R::new(34, 0, x - 40, 40), hint, t.text);
}

/// шаг сетки расстановки, px; линии идут от креста посередине монитора (из neri-lite)
pub const GRID: i32 = 32;
/// откуда притягивают края монитора, крест, бары и соседи; сетка — слабее
const MAGNET: i32 = 12;
const GRID_MAGNET: i32 = 8;
/// поверхность виджета выше видимой части на запас под всплытие (render.rs) и больше на тень
pub const RISE: i32 = 16;
/// поле под тень слева, справа и снизу: мягкая тень уходит на 12 px (3 × 4), окно виджета обязано её вместить, иначе она обрезается по краю окна
pub const MARGIN: i32 = 12;

/// видимая часть виджета, чья поверхность w×h стоит на (x, y): к ней и притягивать
pub fn visible(x: i32, y: i32, w: i32, h: i32) -> R {
    R::new(x + MARGIN, y + RISE, w - 2 * MARGIN, h - RISE - MARGIN)
}

/// одна ось: начало pos у отрезка длиной size. guides — линии (координата, это крест); к линии
/// прилипает начало или конец отрезка, к кресту — ещё и середина. Нет линии рядом — сетка от
/// середины монитора origin (начало или конец на её линии). Возвращает начало и прилип ли к кресту
fn snap_axis(pos: i32, size: i32, origin: i32, guides: &[(i32, bool)]) -> (i32, bool) {
    let mut best: Option<(i32, i32, bool)> = None;
    for &(g, cross) in guides {
        let mid = if cross { Some(g - size / 2) } else { None };
        for c in [Some(g), Some(g - size), mid].into_iter().flatten() {
            let d = (c - pos).abs();
            if d <= MAGNET && best.is_none_or(|b| d < b.0) {
                best = Some((d, c, cross));
            }
        }
    }
    if let Some((_, c, cross)) = best {
        return (c, cross);
    }
    let round = |v: i32| origin + ((v - origin) as f32 / GRID as f32).round() as i32 * GRID;
    let (a, b) = (round(pos), round(pos + size) - size);
    let c = if (a - pos).abs() <= (b - pos).abs() { a } else { b };
    if (c - pos).abs() <= GRID_MAGNET {
        (c, false)
    } else {
        (pos, false)
    }
}

/// куда встать видимой части w×h, которую тянут в (x, y), на мониторе ow×oh: края монитора, крест
/// посередине, кромки баров (bars — горизонтальные линии), стороны других виджетов — встык и
/// вровень; дальше — сетка. Третье — к какой линии креста прилипло (её подсветить)
#[allow(clippy::too_many_arguments)]
pub fn snap(x: i32, y: i32, w: i32, h: i32, ow: i32, oh: i32, bars: &[i32], bars_x: &[i32], others: &[R]) -> (i32, i32, (bool, bool)) {
    let mut gx = vec![(0, false), (ow, false), (ow / 2, true)];
    let mut gy = vec![(0, false), (oh, false), (oh / 2, true)];
    gy.extend(bars.iter().filter(|b| **b > 0 && **b < oh).map(|b| (*b, false)));
    gx.extend(bars_x.iter().filter(|b| **b > 0 && **b < ow).map(|b| (*b, false)));
    for o in others {
        gx.extend([(o.x, false), (o.right(), false)]);
        gy.extend([(o.y, false), (o.bottom(), false)]);
    }
    let (nx, cx) = snap_axis(x, w, ow / 2, &gx);
    let (ny, cy) = snap_axis(y, h, oh / 2, &gy);
    (nx, ny, (cx, cy))
}

/// сетка расстановки под виджетами: лёгкая вуаль для контраста, линии через GRID точками от креста
/// посередине; линия креста горит, пока к ней прилип виджет
pub fn draw_grid(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    ui.cv.fill(R::new(0, 0, w, h), t.bg.alpha(0.3));
    let dot = t.text.fade(0.22);
    for x in ((w / 2) % GRID..w).step_by(GRID as usize) {
        for y in (0..h).step_by(4) {
            ui.cv.fill(R::new(x, y, 1, 1), dot);
        }
    }
    for y in ((h / 2) % GRID..h).step_by(GRID as usize) {
        for x in (0..w).step_by(4) {
            ui.cv.fill(R::new(x, y, 1, 1), dot);
        }
    }
    let (cx, cy) = st.snap_cross;
    let line = |on: bool| if on { (t.red, 2) } else { (t.red.fade(0.45), 1) };
    let (c, lw) = line(cx);
    ui.cv.fill(R::new(w / 2 - lw / 2, 0, lw, h), c);
    let (c, lw) = line(cy);
    ui.cv.fill(R::new(0, h / 2 - lw / 2, w, lw), c);
}

impl State {
    /// доля секунды с последнего замера датчиков — для бегущих графиков
    pub fn sys_phase(&self) -> f32 {
        self.sys.at.map(|a| a.elapsed().as_secs_f32().min(1.0)).unwrap_or(0.0)
    }
}

/// есть ли что возвращать после раскладки
pub fn layout_backup_exists() -> bool {
    crate::config::state_dir().join("widgets-before-layout.json").exists()
}

impl App {
    /// какие виджеты без подложки стоят на светлых обоях: замер по готовой картинке обоев под
    /// каждым (после новых обоев, перестановки, смены настроек). Порог с запасом в обе стороны,
    /// чтобы виджет на границе не мигал темой при каждом пересчёте
    pub fn widget_contrast(&mut self) {
        let out = self.focus_out();
        let (ow, oh) = self.output_size(&out);
        let mut res = std::collections::HashMap::new();
        let mut back = std::collections::HashSet::new();
        for s in self.surfs.values() {
            let SKind::Widget(id) = s.kind else { continue };
            let r = R::new(s.margin.0, s.margin.1, s.w, s.h);
            let luma = match &self.st.wall {
                Some(img) => wall_luma(img, ow, oh, r),
                None => Some(if self.st.t.light { 0.9 } else { 0.1 }),
            };
            let Some(l) = luma else { continue };
            let was = self.st.widget_bg.get(&id).copied();
            let light = match was {
                Some(true) => l > 0.45,
                Some(false) => l > 0.58,
                None => l > 0.52,
            };
            res.insert(id, light);
            if let Some(img) = &self.st.wall {
                if self.st.set.widget_auto_plate && wall_needs_backing(img, ow, oh, r, light) {
                    back.insert(id);
                }
            }
        }
        if res != self.st.widget_bg || back != self.st.widget_back {
            self.st.widget_bg = res;
            self.st.widget_back = back;
            self.dirty_where(|k| matches!(k, SKind::Widget(_)));
        }
    }

    /// поверхности виджетов — по списку из настроек
    pub fn sync_widgets(&mut self) {
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        // положение в долях монитора: у прежних виджетов (только x, y) считается один раз; дальше пиксели берутся из долей, и при смене
        // разрешения или масштаба виджет остаётся на том же месте экрана
        let (ow0, oh0) = self.output_size(&out);
        if ow0 > 0 && oh0 > 0 {
            for w in self.st.set.widgets.iter_mut() {
                if w.fx < 0.0 && w.x >= 0 && w.y >= 0 {
                    w.fx = w.x as f32 / ow0 as f32;
                    w.fy = w.y as f32 / oh0 as f32;
                } else if w.fx >= 0.0 && w.fy >= 0.0 {
                    w.x = (w.fx * ow0 as f32).round() as i32;
                    w.y = (w.fy * oh0 as f32).round() as i32;
                }
            }
        }
        let hide = crate::desk::place::widgets_hidden(&self.st, &out);
        let want: Vec<Widget> = self.st.set.widgets.iter().filter(|w| w.on && !self.st.locked && !hide).cloned().collect();
        // лишние — закрыть
        let have: Vec<(u32, u32)> = self.surfs.iter().filter_map(|(sid, s)| if let SKind::Widget(id) = s.kind { if s.closing { None } else { Some((*sid, id)) } } else { None }).collect();
        for (sid, id) in &have {
            if !want.iter().any(|w| w.id == *id) {
                self.close(*sid);
            }
        }
        let (top, _, _, left) = self.bar_reserve(&out);
        let mut auto_y = top + 40;
        for w in want {
            let (ww, wh) = size_of(&w);
            let (mut x, mut y) = (w.x, w.y);
            if x < 0 || y < 0 {
                // место по умолчанию — у левого края, за боковым баром, если он там
                x = left + 48;
                y = auto_y;
                auto_y += wh + 16;
            }
            let (x0, x1, y0, y1) = self.widget_bounds(&out, ww, wh);
            x = x.clamp(x0, x1);
            y = y.clamp(y0, y1);
            let raised = self.st.editing;
            let sid = have.iter().find(|(_, id)| *id == w.id).map(|(s, _)| *s);
            match sid {
                None => {
                    let s = self.mk(SKind::Widget(w.id), &out, if raised { Layer::Top } else { Layer::Bottom }, "neri-widget", Anchor::TOP | Anchor::LEFT, (ww, wh), (y, 0, 0, x), -1, KeyboardInteractivity::None);
                    if let Some(s) = self.surfs.get_mut(&s) {
                        s.margin = (x, y);
                        s.applied = (x, y);
                    }
                }
                Some(sid) => {
                    // этот виджет сейчас тащат — его ведёт on_drag
                    let dragged = self.press.as_ref().map(|p| p.sid == sid && p.moved).unwrap_or(false);
                    if !dragged {
                        self.move_surface(sid, x, y);
                    }
                    if let Some(s) = self.surfs.get_mut(&sid) {
                        if s.w != ww || s.h != wh {
                            s.layer.set_size(ww as u32, wh as u32);
                        }
                        s.layer.set_layer(if raised { Layer::Top } else { Layer::Bottom });
                        s.layer.commit();
                        s.dirty = true;
                    }
                }
            }
        }
        self.widget_contrast();
    }

    /// где может стоять поверхность виджета ww×wh на out: видимая часть — между барами и внутри
    /// монитора (запас под всплытие может уйти под верхний бар; выше края — нет: y < 0 значит «ещё не ставили»)
    pub fn widget_bounds(&self, out: &str, ww: i32, wh: i32) -> (i32, i32, i32, i32) {
        let (ow, oh) = self.output_size(out);
        let (bt, br, bb, bl) = self.bar_reserve(out);
        let top = (bt - RISE).max(0);
        (bl - MARGIN, (ow - br - ww + MARGIN).max(bl - MARGIN), top, (oh - bb - wh + MARGIN).max(top))
    }

    /// изменилось только то, что касается виджетов (подложка, отделка, параметры): перестроить виджеты и перерисовать их и окно настроек,
    /// не гоняя весь разбор настроек. Запись на диск — не чаще раза в четверть секунды (ползунок шлёт десятки изменений в секунду)
    /// «сохранить как новый дизайн»: настройки этого виджета — в личную библиотеку отдельным файлом; сам виджет и все прежние дизайны не трогаются
    pub fn save_widget_design(&mut self, id: u32) {
        let Some(w) = self.st.set.widgets.iter().find(|w| w.id == id).cloned() else { return };
        let kind = crate::i18n::tr(crate::widgetkind::name(&w.kind)).to_string();
        let design = crate::widgetkind::get(&w.kind).and_then(|k| crate::widgetchrome::designs_of(k).into_iter().find(|d| d.0 == w.design)).map(|d| crate::i18n::tr(d.1).to_string()).unwrap_or_default();
        let base = if design.is_empty() { kind } else { format!("{kind} · {design}") };
        let name = format!("{base} — {}", crate::i18n::tr("моя версия"));
        match crate::widgetlib::save_new(&w, &name) {
            Ok(d) => self.toast_note(crate::i18n::tr("дизайн сохранён"), &d.name),
            Err(e) => self.toast_note(crate::i18n::tr("не вышло сохранить дизайн"), &e),
        }
        self.dirty(&SKind::Modal);
    }

    pub fn widgets_changed(&mut self) {
        self.sync_widgets();
        self.dirty_where(|k| matches!(k, SKind::Widget(_) | SKind::Modal));
        thread_local! {
            static LAST: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
        }
        if LAST.with(|l| l.get()).is_none_or(|t| t.elapsed().as_millis() > 250) {
            LAST.with(|l| l.set(Some(std::time::Instant::now())));
            self.save_now();
        }
    }

    /// файл, где лежит набор виджетов и вид до последней раскладки
    fn layout_backup_path() -> std::path::PathBuf {
        crate::config::state_dir().join("widgets-before-layout.json")
    }

    /// применить раскладку номер `i`: прежний набор и вид запоминаются, виджеты прежней раскладки заменяются, остальные выключаются (не удаляются)
    pub fn apply_layout(&mut self, i: usize) {
        let Some(l) = crate::layouts::all().into_iter().nth(i) else { return };
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        let (ow, oh) = self.output_size(&out);
        let s = &mut self.st.set;
        let backup = serde_json::json!({"widgets": s.widgets, "look": s.widget_look, "panel": s.widget_panel, "alpha": s.widget_alpha});
        crate::config::put_bytes(Self::layout_backup_path(), serde_json::to_string_pretty(&backup).unwrap_or_default(), "the widget layout backup");
        s.widgets.retain(|w| w.layout.is_empty());
        for w in s.widgets.iter_mut() {
            w.on = false;
        }
        let first = s.next_widget_id();
        let new = crate::layouts::build(&l, ow, oh, first);
        self.st.sel_widget = new.first().map_or(0, |w| w.id);
        s.widgets.extend(new);
        s.widget_look = l.look.clone();
        s.widget_panel = l.panel.clone();
        self.st.layout_note = Some(l.id.clone());
        self.settings_changed();
    }

    /// вернуть набор и вид, как были до последней раскладки
    pub fn restore_layout(&mut self) {
        let path = Self::layout_backup_path();
        let Some(v) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else { return };
        let s = &mut self.st.set;
        if let Some(ws) = v.get("widgets").and_then(|w| serde_json::from_value::<Vec<Widget>>(w.clone()).ok()) {
            s.widgets = ws;
        }
        if let Some(x) = v.get("look").and_then(|x| x.as_str()) {
            s.widget_look = x.into();
        }
        if let Some(x) = v.get("panel").and_then(|x| x.as_str()) {
            s.widget_panel = x.into();
        }
        if let Some(x) = v.get("alpha").and_then(|x| x.as_f64()) {
            s.widget_alpha = x as f32;
        }
        crate::config::rm_file(path);
        self.st.layout_note = None;
        self.st.sel_widget = self.st.set.widgets.first().map_or(0, |w| w.id);
        self.settings_changed();
    }

    /// сохранить включённые виджеты как свою раскладку «My layout N» в ~/.config/neri/layouts
    pub fn save_layout(&mut self) {
        let out = self.focus_out();
        if out.is_empty() {
            return;
        }
        let (ow, oh) = self.output_size(&out);
        let dir = crate::layouts::user_dir();
        crate::config::mkdirs(&dir);
        let n = (1..1000).find(|n| !dir.join(format!("my-layout-{n}.json")).exists()).unwrap_or(1000);
        let json = crate::layouts::snapshot_json(&format!("My layout {n}"), &self.st.set, ow, oh);
        if std::fs::write(dir.join(format!("my-layout-{n}.json")), json).is_ok() {
            crate::layouts::invalidate();
        }
        self.dirty(&SKind::Modal);
    }

    /// расстановка модулей бара: только бар (рамки и ручки у модулей) и панель «готово / сохранить дизайн бара»; виджеты не показываются в
    /// режиме расстановки и не двигаются
    pub fn set_bar_editing(&mut self, on: bool) {
        self.st.bar_editing = on;
        if on {
            let out = self.focus_out();
            if self.find(&SKind::EditBar).is_empty() {
                let top = self.bar_bottom(&out) + 12;
                self.mk(SKind::EditBar, &out, Layer::Overlay, "neri-menu", Anchor::TOP, (EDITBAR_W, 52), (top, 0, 0, 0), -1, KeyboardInteractivity::Exclusive);
            }
        } else if !self.st.editing {
            self.close_kind(&SKind::EditBar);
        }
        self.dirty(&SKind::Bar);
    }

    pub fn set_editing(&mut self, on: bool) {
        self.st.editing = on;
        if on {
            let out = self.focus_out();
            if self.find(&SKind::EditGrid).is_empty() {
                // над обоями, под окнами и под поднятыми виджетами; мышь проходит насквозь
                let id = self.mk(SKind::EditGrid, &out, Layer::Bottom, "neri-grid", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
                if let Some(s) = self.surfs.get_mut(&id) {
                    s.input = Some(vec![]);
                }
            }
            if self.find(&SKind::EditBar).is_empty() {
                let top = self.bar_bottom(&out) + 12;
                self.mk(SKind::EditBar, &out, Layer::Overlay, "neri-menu", Anchor::TOP, (EDITBAR_W, 52), (top, 0, 0, 0), -1, KeyboardInteractivity::Exclusive);
            }
        } else {
            if !self.st.bar_editing {
                self.close_kind(&SKind::EditBar);
            }
            self.close_kind(&SKind::EditGrid);
            self.st.snap_cross = (false, false);
        }
        self.sync_widgets();
        self.dirty_where(|k| matches!(k, SKind::Widget(_)));
    }

    pub fn open_widget_menu(&mut self, id: u32) {
        let Some(w) = self.st.set.widgets.iter().find(|w| w.id == id).cloned() else { return };
        let (x, y) = self.surfs.values().find(|s| s.kind == SKind::Widget(id)).map(|s| s.margin).unwrap_or((100, 100));
        let (ww, _) = size_of(&w);
        let out = self.focus_out();
        let title = crate::tf!("виджет: {}", "widget: {}", "widget: {}", crate::i18n::tr(crate::widgetkind::name(&w.kind)));
        self.open_menu(MenuState::new(&out, x + ww - 30, y + 30, &title, widget_menu(&w)));
    }

    pub fn widget_key(&mut self, e: &KeyEvent) {
        if e.keysym == Keysym::Escape && self.st.editing {
            self.set_editing(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_with_its_own_size_has_that_surface_and_the_nearest_class() {
        let mut w = Widget::new(1, "clock");
        let preset = size_of(&w);
        (w.cw, w.ch) = (300, 100);
        assert_eq!(size_of(&w), (300 + 2 * MARGIN, 100 + RISE + MARGIN));
        assert_ne!(size_of(&w), preset);
        // маленький прямоугольник — класс s, большой — l; без своего размера — как выбрано
        (w.cw, w.ch) = (150, 70);
        assert_eq!(size_class(&w), "s");
        (w.cw, w.ch) = (500, 300);
        assert_eq!(size_class(&w), "l");
        (w.cw, w.ch) = (0, 0);
        w.size = "l".into();
        assert_eq!(size_class(&w), "l");
        // выбор размера из набора сбрасывает свой
        (w.cw, w.ch) = (300, 100);
        set_opt(&mut w, "size", "s");
        assert_eq!((w.cw, w.ch, w.size.as_str()), (0, 0, "s"));
    }

    #[test]
    fn iso_weeks_match_the_standard() {
        let w = |y, m, d| iso_week(days_from_civil(y, m, d));
        assert_eq!(w(2026, 1, 1), 1, "1 Jan 2026 is a Thursday: week 1");
        assert_eq!(w(2024, 12, 30), 1, "30 Dec 2024 belongs to week 1 of 2025");
        assert_eq!(w(2021, 1, 3), 53, "3 Jan 2021 is still week 53 of 2020");
        assert_eq!(w(2026, 11, 19), 47);
        assert_eq!(w(2026, 12, 28), 53, "2026 has 53 weeks");
        // понедельник и воскресенье одной недели — один номер
        assert_eq!(w(2026, 6, 15), w(2026, 6, 21));
        assert_ne!(w(2026, 6, 21), w(2026, 6, 22));
    }

    #[test]
    fn civil_dates_round_trip() {
        for (y, m, d) in [(1970, 1, 1), (2000, 2, 29), (2026, 11, 19), (2100, 3, 1), (1999, 12, 31)] {
            assert_eq!(civil_from_days(days_from_civil(y, m, d)), (y, m, d));
        }
    }

    #[test]
    fn weekends_follow_the_region() {
        // 0 = пн … 6 = вс
        let sat_sun: Vec<i32> = (0..7).filter(|d| is_weekend(*d, "satsun")).collect();
        let fri_sat: Vec<i32> = (0..7).filter(|d| is_weekend(*d, "frisat")).collect();
        assert_eq!(sat_sun, vec![5, 6]);
        assert_eq!(fri_sat, vec![4, 5]);
        assert_eq!(is_weekend(6, "garbage"), true, "unknown value: the default weekend");
    }

    #[test]
    fn calendar_week_starts_where_asked() {
        // 1 ноября 2026 — воскресенье: в столбце 6 при неделе с понедельника, в столбце 0 с воскресенья
        let first = days_from_civil(2026, 11, 1);
        let col = |s: &str| ((first + 3).rem_euclid(7) as i32 - week_start_col(s)).rem_euclid(7);
        assert_eq!((col("mon"), col("sun"), col("sat")), (6, 0, 1));
        assert_eq!(week_start_col("whatever"), 0);
    }

    #[test]
    fn widgets_stick_to_edges_neighbours_cross_and_grid() {
        let (ow, oh) = (1920, 1080);
        // у левого края — к краю; правым краем — к правому краю монитора
        assert_eq!(snap(9, 300, 200, 100, ow, oh, &[], &[], &[]).0, 0);
        assert_eq!(snap(1715, 300, 200, 100, ow, oh, &[], &[], &[]).0, 1720);
        // серединой к кресту — и он горит
        let (x, _, cross) = snap(855, 300, 200, 100, ow, oh, &[], &[], &[]);
        assert_eq!((x, cross.0), (860, true));
        // встык справа к соседу и вровень с его верхом
        let n = R::new(400, 300, 200, 100);
        assert_eq!(snap(607, 500, 100, 100, ow, oh, &[], &[], &[n]).0, 600);
        assert_eq!(snap(700, 306, 100, 100, ow, oh, &[], &[], &[n]).1, 300);
        // к нижней кромке бара сверху
        assert_eq!(snap(300, 40, 100, 100, ow, oh, &[36], &[], &[]).1, 36);
        // к кромке бокового бара слева
        assert_eq!(snap(41, 300, 100, 100, ow, oh, &[], &[36], &[]).0, 36);
        // в стороне от всего — линия сетки (от середины: 960 + клетки), далеко от неё — как есть
        assert_eq!(snap(990, 701, 100, 100, ow, oh, &[], &[], &[]).0, 992);
        assert_eq!(snap(1010, 701, 100, 100, ow, oh, &[], &[], &[]).0, 1010);
        assert_eq!(snap(300, 703, 100, 100, ow, oh, &[], &[], &[]).1, 700);
    }

    #[test]
    fn visible_part_leaves_rise_and_shadow() {
        // окно 364×132: слева и справа поле под тень (12), сверху запас под всплытие (16), снизу поле под тень (12)
        let v = visible(48, 100, 364, 132);
        assert_eq!((v.x, v.y, v.w, v.h), (60, 116, 340, 104));
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;
    use crate::font::{px, Fonts};

    /// содержимое часов (цифры, дата, полоса секунд) должно умещаться в карточку каждого размера: раньше полоса секунд выходила за её нижний край.
    /// Шрифты в тесте (во временном доме) шире установленных, так что карточка с запасом и для обоих
    #[test]
    fn the_clock_content_fits_its_card_at_every_size() {
        let mut f = Fonts::new();
        let mut short: Vec<String> = vec![];
        let dates = ["Wednesday, 30 September", "Donnerstag, 30. September", "понедельник, 30 сентября", "Mittwoch, 30. Dezember", "quarta-feira, 30 de setembro"]; // i18n-ok
        for (i, (size, big)) in [("s", 48u16), ("m", 64), ("l", 96)].into_iter().enumerate() {
            let face = px(big);
            let digits = f.width(face, "12:59") + 6 + f.width(PX, "PM") + 8;
            let date = dates.iter().map(|d| f.width(PX, d)).max().unwrap_or(0);
            let pad = 14;
            let need_w = (digits.max(date) + 2 * pad) as i32;
            let need_h = pad + f.line(face) + 6 + 24 + 4 + pad;
            let (bw, bh) = crate::widgetkind::get("clock").unwrap().sizes[i];
            eprintln!("clock {size}: needs {need_w}x{need_h}, has {bw}x{bh}");
            if bw < need_w || bh < need_h {
                short.push(format!("clock {size}: card {bw}x{bh}, the content needs {need_w}x{need_h}"));
            }
        }
        assert!(short.is_empty(), "{short:?}");
    }
}

#[cfg(test)]
mod backing_tests {
    use super::*;
    use crate::gfx::Img;

    fn flat(c: u32) -> Img {
        Img { w: 64, h: 64, px: vec![c; 64 * 64] }
    }

    /// a checkerboard of two colours, cells of 4 px: busy at the scale of text
    fn busy(a: u32, b: u32) -> Img {
        Img { w: 64, h: 64, px: (0..64 * 64).map(|i| if ((i % 64) / 4 + (i / 64) / 4) % 2 == 0 { a } else { b }).collect() }
    }

    const R: R = R { x: 8, y: 8, w: 48, h: 48 };

    #[test]
    fn a_calm_wallpaper_needs_no_plate_and_a_busy_or_middling_one_does() {
        // calm and dark under light ink, calm and bright under dark ink: readable by themselves
        assert!(!wall_needs_backing(&flat(0xff101018), 64, 64, R, false));
        assert!(!wall_needs_backing(&flat(0xffeeeeee), 64, 64, R, true));
        // black and white cells: whichever ink is chosen, half the pixels are its own colour
        assert!(wall_needs_backing(&busy(0xff000000, 0xffffffff), 64, 64, R, false));
        assert!(wall_needs_backing(&busy(0xff000000, 0xffffffff), 64, 64, R, true));
        // a flat mid-grey: neither white nor black ink reaches 4.5:1 on it
        assert!(wall_needs_backing(&flat(0xff808080), 64, 64, R, false));
        // degenerate inputs never ask for a plate
        assert!(!wall_needs_backing(&Img { w: 0, h: 0, px: vec![] }, 64, 64, R, false));
    }
}
