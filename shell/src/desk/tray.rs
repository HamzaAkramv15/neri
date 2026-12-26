// Правый край панели задач режима «стол»: стрелка трея (программы со значками в трее), значки сети, звука и батареи (панель управления),
// часы (календарь) и узкая полоса «показать стол». Новых данных здесь нет: трей, звук и сеть те же, что у бара, всплывашки те же
// (tray, control, cal). Трей с бара не убирается: значки остаются и там.

use super::taskbar::{self, Edge, PLATE_H};
use crate::app::{App, State};
use crate::gfx::R;
use crate::orbitkit;
use crate::ui::{Act, Cur, Ui};
use crate::popkit::{fill as round_fill, ring};

/// узкая полоса «показать стол» у самого края и просвет перед ней
const SLIVER: i32 = 10;
const GAP: i32 = 4;
/// часы: ширина клетки вдоль панели и высота у бокового края
const CLOCK_W: i32 = 88;
const CLOCK_H: i32 = 44;
const CHEV: i32 = 28;
const GLYPH: i32 = 16;
const GLYPH_GAP: i32 = 8;
/// клетка значков состояния: поля по краям
const STATUS_PAD: i32 = 10;
const CELL: i32 = 36;
/// плашка со счётчиком на колокольчике: высота и кегль числа
const BADGE: i32 = 16;
const BADGE_FONT: u16 = 11;

/// какие значки состояния есть: сеть, звук, батарея (батареи у настольного компьютера нет)
pub fn status_glyphs(st: &State) -> Vec<&'static str> {
    let mut v = vec![if st.sys.wifi { "wifi" } else { "lan" }, if st.audio.muted { "mute" } else { "speaker" }];
    if st.sys.bat.is_some() {
        v.push("battery");
    }
    v
}

/// ширина значка состояния: батарея рисуется клетками по 2 px (22), остальные 16
fn glyph_w(name: &str) -> i32 {
    if name == "battery" { 22 } else { GLYPH }
}

/// ширина клетки состояния по значкам
fn status_w(glyphs: &[&str]) -> i32 {
    2 * STATUS_PAD + glyphs.iter().map(|g| glyph_w(g)).sum::<i32>() + (glyphs.len() as i32 - 1).max(0) * GLYPH_GAP
}

/// есть ли что показать за стрелкой трея
pub fn has_tray(st: &State) -> bool {
    crate::popups::tray_items(st).next().is_some()
}

/// что есть на правом краю: стрелка трея, значки состояния (их ширина, 0 — нет), часы, колокольчик уведомлений, буфер обмена
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub tray: bool,
    pub status: i32,
    pub clock: bool,
    pub notif: bool,
    pub clip: bool,
}

/// клетки правого края: каждая может отсутствовать; полоса «показать стол» есть всегда
#[derive(Clone, Copy, Debug)]
pub struct Cells {
    pub chev: Option<R>,
    pub clip: Option<R>,
    pub notif: Option<R>,
    pub status: Option<R>,
    pub clock: Option<R>,
    pub sliver: R,
}

impl Cells {
    #[cfg(test)]
    pub fn all(&self) -> Vec<R> {
        let mut v = vec![self.sliver];
        v.extend([self.chev, self.clip, self.notif, self.status, self.clock].into_iter().flatten());
        v
    }
}

/// что показывать по настройкам: часы и значки состояния — если их место панель задач (desk/place.rs), остальное — если включено
pub fn parts(st: &State) -> Parts {
    let set = &st.set;
    let glyphs = super::place::control_in_tray(set).then(|| status_w(&status_glyphs(st))).unwrap_or(0);
    Parts { tray: has_tray(st), status: glyphs, clock: super::place::cal_in_tray(set), notif: super::place::notif_in_tray(set), clip: super::place::clip_in_tray(set) }
}

/// сколько места правый край берёт у записей: вдоль края панели (ширина у нижнего и верхнего, высота у бокового)
pub fn reserve(st: &State, edge: Edge) -> i32 {
    if !st.set.desk_tray {
        return 0;
    }
    reserve_of(parts(st), edge)
}

fn reserve_of(p: Parts, edge: Edge) -> i32 {
    let side = edge.side();
    let mut n = 6 + SLIVER;
    if p.clock {
        // вертикально: часы в два ряда цифр
        n += GAP + if side { CLOCK_H } else { CLOCK_W };
    }
    if p.status > 0 {
        n += GAP + if side { CELL } else { p.status };
    }
    for on in [p.notif, p.clip] {
        if on {
            n += GAP + CELL;
        }
    }
    if p.tray {
        n += GAP + if side { CHEV } else { CHEV };
    }
    n
}

/// клетки правого края внутри плашки `plate` (координаты поверхности)
pub fn cells(st: &State, plate: R, edge: Edge) -> Cells {
    cells_of(parts(st), plate, edge)
}

fn cells_of(p: Parts, plate: R, edge: Edge) -> Cells {
    if edge.side() {
        // снизу вверх: полоса, часы, состояние, колокольчик, буфер, стрелка
        let x = plate.x + (PLATE_H - CELL) / 2;
        let mut y = plate.bottom() - 6 - SLIVER;
        let sliver = R::new(plate.x + 6, y, PLATE_H - 12, SLIVER);
        let mut put = |on: bool, h: i32, x: i32, w: i32| {
            on.then(|| {
                y -= GAP + h;
                R::new(x, y, w, h)
            })
        };
        let clock = put(p.clock, CLOCK_H, plate.x + 2, PLATE_H - 4);
        let status = put(p.status > 0, CELL, x, CELL);
        let notif = put(p.notif, CELL, x, CELL);
        let clip = put(p.clip, CELL, x, CELL);
        let chev = put(p.tray, CHEV, x, CELL);
        return Cells { chev, clip, notif, status, clock, sliver };
    }
    let h = CELL;
    let y = plate.y + (PLATE_H - h) / 2;
    let sliver = R::new(plate.right() - 6 - SLIVER, plate.y + 6, SLIVER, PLATE_H - 12);
    let mut x = sliver.x;
    let mut put = |on: bool, w: i32| {
        on.then(|| {
            x -= GAP + w;
            R::new(x, y, w, h)
        })
    };
    let clock = put(p.clock, CLOCK_W);
    let status = put(p.status > 0, p.status);
    let notif = put(p.notif, CELL);
    let clip = put(p.clip, CELL);
    let chev = put(p.tray, CHEV);
    Cells { chev, clip, notif, status, clock, sliver }
}

/// всплывашка встаёт у панели задач: с той стороны, где панель, на 6 px от неё; вдоль края — у кнопки `at`. Возвращает (x, верх с подъёмом 12)
pub fn place(screen: (i32, i32), bar: (i32, i32, i32, i32), edge: Edge, at: (i32, i32), (w, h): (i32, i32)) -> (i32, i32) {
    let (ow, oh) = screen;
    let (bt, br, bb, bl) = bar;
    let tb = taskbar::TB_H;
    let clampx = |x: i32| x.clamp(6, (ow - w - 6).max(6));
    let clampy = |y: i32| y.clamp(6, (oh - h - 6).max(6));
    let (x, y) = match edge {
        Edge::Bottom => (clampx(at.0 - w / 2), (oh - bb - tb - 6 - h).max(0)),
        Edge::Top => (clampx(at.0 - w / 2), bt + tb + 6),
        Edge::Left => (bl + tb + 6, clampy(at.1 - h / 2)),
        Edge::Right => ((ow - br - tb - 6 - w).max(0), clampy(at.1 - h / 2)),
    };
    (x, (y - 12).max(0))
}

/// рисует правый край; плашка `plate` уже нарисована
pub fn draw(ui: &mut Ui, st: &State, plate: R, edge: Edge) {
    if !st.set.desk_tray {
        return;
    }
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let side = edge.side();
    let Cells { chev, clip, notif, status, clock, sliver } = cells(st, plate, edge);
    let open = |k: &str| st.popup_is(k);
    let rad = tk.radii.sm;
    // полоса «показать стол»: тонкая метка у края, при наведении ярче; если свернули окна, залита акцентом
    let hot = ui.hover(sliver);
    let back = !st.niri.show_back.is_empty();
    let sc = if back { roles.accent.alpha(0.55) } else if hot { tk.surface_hover.alpha(0.95) } else { roles.text_sub.alpha(0.22) };
    let sr = if side { R::new(sliver.x, sliver.y + sliver.h / 2 - 2, sliver.w, 4) } else { R::new(sliver.x + sliver.w / 2 - 2, sliver.y, 4, sliver.h) };
    round_fill(ui, if hot { sliver } else { sr }, 4, sc);
    ui.note(neri_px::a11y::Role::Button, "показать стол", "", sliver, false, back, true, 0.0);
    ui.zone(sliver, Act::TbShow, Cur::Pointer);
    // часы: время и дата; клик — календарь
    if let Some(clock) = clock {
        let hc = ui.hover(clock) || open("cal");
        if hc {
            round_fill(ui, clock, rad, tk.surface_hover.alpha(0.9));
        }
        let tm = crate::clock::local_now();
        let time = crate::clock::clock_text(&tm, false);
        if side {
            let (a, b) = (crate::clock::hour_text(&tm), format!("{:02}", tm.min));
            ui.text_center(neri_px::font::px(14), R::new(clock.x, clock.y + 4, clock.w, 18), &a, roles.text);
            ui.text_center(neri_px::font::px(14), R::new(clock.x, clock.y + 22, clock.w, 18), &b, roles.text_sub);
        } else {
            let date = crate::bar::bar_date(&tm, &st.set.date_style, crate::i18n::tr(crate::clock::RU_DAY[tm.wday as usize]));
            ui.text_center(neri_px::font::px(14), R::new(clock.x, clock.y + 2, clock.w, 17), &time, roles.text);
            ui.text_center(orbitkit::micro(), R::new(clock.x, clock.y + 19, clock.w, 14), &date, roles.text_sub);
        }
        ui.note(neri_px::a11y::Role::Button, "часы и календарь", &time, clock, false, open("cal"), true, 0.0);
        ui.zone(clock, Act::TbPop("cal"), Cur::Pointer);
    }
    // состояние: сеть, звук, батарея одним нажатием в панель управления
    if let Some(status) = status {
        let hs = ui.hover(status) || open("control");
        if hs {
            round_fill(ui, status, rad, tk.surface_hover.alpha(0.9));
        }
        if open("control") {
            ring(ui, status, rad, roles.accent.alpha(0.4));
        }
        let gl = status_glyphs(st);
        if side {
            orbitkit::glyph(ui, gl[0], status, GLYPH, if hs { roles.text } else { roles.text_sub });
        } else {
            let mut x = status.x + STATUS_PAD;
            for g in gl.iter() {
                let w = glyph_w(g);
                let cell = R::new(x, status.y, w, status.h);
                let dim = (*g == "mute") || (*g == "lan" && !st.sys.online);
                let ink = if dim { roles.text_sub.alpha(0.55) } else if hs { roles.text } else { roles.text_sub };
                if *g == "battery" {
                    if let Some(b) = st.sys.bat {
                        let low = b.pct <= 15 && !b.charging && !b.plugged;
                        let fill = if low { roles.error } else if b.charging || b.plugged { roles.success } else { roles.accent };
                        ui.cv.battery(cell.x, status.y + (status.h - 14) / 2, 2, b.pct as f32 / 100.0, crate::gfx::BatteryColors { body: ink, fill, empty: roles.text_sub.alpha(0.18) });
                    }
                } else {
                    orbitkit::glyph(ui, g, cell, GLYPH, ink);
                }
                x += w + GLYPH_GAP;
            }
        }
        ui.note(neri_px::a11y::Role::Button, "сеть, звук, питание", "", status, false, open("control"), true, 0.0);
        ui.zone(status, Act::TbPop("control"), Cur::Pointer);
    }
    // колокольчик: число непрочитанных; клик — центр уведомлений у панели
    if let Some(c) = notif {
        let hc = ui.hover(c) || open("notifs");
        if hc {
            round_fill(ui, c, rad, tk.surface_hover.alpha(0.9));
        }
        let n = st.notifs.unread;
        let dnd = crate::notif::dnd_on(&st.set);
        let ink = if hc || n > 0 { roles.text } else { roles.text_sub };
        orbitkit::glyph(ui, if dnd { "bell-off" } else { "bell" }, c, GLYPH, ink);
        if n > 0 && !dnd {
            let label = if n > 9 { "9+".to_string() } else { n.to_string() };
            let bw = BADGE.max(ui.w(neri_px::font::px(BADGE_FONT), &label) + 8);
            let b = R::new(c.right() - bw - 1, c.y + 1, bw, BADGE);
            round_fill(ui, R::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2), BADGE / 2 + 1, roles.surface);
            round_fill(ui, b, BADGE / 2, roles.accent);
            ui.text_center(neri_px::font::px(BADGE_FONT), b, &label, tk.on_accent);
        }
        let name = if n > 0 { crate::tf!("уведомления: {} новых", "notifications: {} new", "notificações: {} novas", n) } else { crate::i18n::tr("уведомления").to_string() };
        ui.note(neri_px::a11y::Role::Button, &name, "", c, false, open("notifs"), true, 0.0);
        ui.zone(c, Act::TbPop("notifs"), Cur::Pointer);
    }
    // буфер обмена: история, окно встаёт у панели
    if let Some(c) = clip {
        let open_clip = st.modal == Some(crate::app::Modal::Clipboard);
        let hc = ui.hover(c) || open_clip;
        if hc {
            round_fill(ui, c, rad, tk.surface_hover.alpha(0.9));
        }
        orbitkit::glyph(ui, "clipboard", c, GLYPH, if hc { roles.text } else { roles.text_sub });
        ui.note(neri_px::a11y::Role::Button, "буфер обмена", "", c, false, open_clip, true, 0.0);
        ui.zone(c, Act::TbPop("clip"), Cur::Pointer);
    }
    // стрелка трея
    if let Some(c) = chev {
        let hc = ui.hover(c) || open("tray");
        if hc {
            round_fill(ui, c, rad, tk.surface_hover.alpha(0.9));
        }
        crate::popkit::icon_in(ui, "overflow", c, 16, if hc { roles.text } else { roles.text_sub });
        ui.note(neri_px::a11y::Role::Button, "значки трея", "", c, false, open("tray"), true, 0.0);
        ui.zone(c, Act::TbPop("tray"), Cur::Pointer);
    }
}

impl App {
    /// кнопка правого края открыла всплывашку `kind` (или закрыла, если она уже открыта)
    pub fn tb_pop(&mut self, kind: &'static str, out: &str, ax: i32, ay: i32) {
        if kind == "clip" {
            self.tb_clip(out, ax, ay);
            return;
        }
        self.open_popup_from(kind, out, (ax, ay), true);
    }

    /// кнопка буфера обмена: окно истории встаёт у панели задач (второе нажатие закрывает), а не у курсора
    fn tb_clip(&mut self, out: &str, ax: i32, ay: i32) {
        use crate::app::Modal;
        if self.st.modal == Some(Modal::Clipboard) {
            self.toggle_modal(Modal::Clipboard, false);
            return;
        }
        self.close_popup();
        self.close_menu();
        let screen = self.output_size(out);
        let (w, h) = crate::clipui::size(&self.st.set);
        let (x, top) = place(screen, self.bar_reserve(out), Edge::parse(&self.st.set.desk_taskbar_edge), (ax, ay), (w, h));
        self.tb_clip_at = Some((out.to_string(), (x, top)));
        self.toggle_modal(Modal::Clipboard, false);
        self.tb_clip_at = None;
    }

    /// «показать стол»: окна текущего стола монитора сворачиваются; второе нажатие возвращает те же окна
    pub fn tb_show_desktop(&mut self, out: &str) {
        let n = &mut self.st.niri;
        if !n.show_back.is_empty() {
            let ids = std::mem::take(&mut n.show_back);
            for id in ids {
                if n.win(id).is_some_and(|w| n.hidden.contains(&w.id)) {
                    n.restore(id);
                }
            }
            return;
        }
        let Some(active) = n.active_ws(out).map(|w| w.id) else { return };
        let ids: Vec<u64> = n.wins.iter().filter(|w| w.ws == Some(active) && !n.is_min(w)).map(|w| w.id).collect();
        for id in &ids {
            n.minimize(*id);
        }
        n.show_back = ids;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_popup_stands_at_the_taskbar_edge_and_stays_on_screen() {
        for (edge, bar) in [(Edge::Bottom, (0, 0, 0, 0)), (Edge::Bottom, (44, 0, 0, 0)), (Edge::Top, (0, 0, 50, 0)), (Edge::Left, (0, 0, 0, 0)), (Edge::Right, (0, 0, 0, 0))] {
            for at in [(0, 0), (960, 540), (1900, 1070)] {
                let (x, top) = place((1920, 1080), bar, edge, at, (420, 500));
                let y = top + 12;
                assert!(x >= 6 && x + 420 <= 1920 - 6, "{edge:?} {at:?}: inside across");
                assert!(y >= 0 && y + 500 <= 1080, "{edge:?} {at:?}: inside down");
                match edge {
                    Edge::Bottom => assert!(y + 500 <= 1080 - bar.2 - taskbar::TB_H, "above the taskbar"),
                    Edge::Top => assert!(y >= bar.0 + taskbar::TB_H, "below the taskbar"),
                    Edge::Left => assert!(x >= taskbar::TB_H),
                    Edge::Right => assert!(x + 420 <= 1920 - taskbar::TB_H),
                }
            }
        }
    }

    #[test]
    fn the_cells_sit_inside_the_plate_without_overlap() {
        let wifi = status_w(&["wifi", "speaker"]);
        let bat = status_w(&["wifi", "speaker", "battery"]);
        let mut cases = vec![];
        for tray in [false, true] {
            for status in [0, wifi, bat] {
                for (clock, notif, clip) in [(true, false, false), (false, false, false), (true, true, true), (false, true, false)] {
                    cases.push(Parts { tray, status, clock, notif, clip });
                }
            }
        }
        for p in cases {
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                let plate = if edge.side() { R::new(8, 8, PLATE_H, 700) } else { R::new(8, 0, 1200, PLATE_H) };
                let c = cells_of(p, plate, edge);
                let all = c.all();
                assert_eq!(all.len(), 1 + p.tray as usize + p.clock as usize + p.notif as usize + p.clip as usize + (p.status > 0) as usize, "{p:?}: a cell for what is on and none for what is off");
                for r in &all {
                    assert!(r.x >= plate.x && r.right() <= plate.right() && r.y >= plate.y && r.bottom() <= plate.bottom(), "{edge:?} {p:?}: {r:?} inside {plate:?}");
                }
                for (i, a) in all.iter().enumerate() {
                    for b in all.iter().skip(i + 1) {
                        assert!(a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y, "{edge:?} {p:?}: {a:?} and {b:?} overlap");
                    }
                }
                // the entries get what is left: the reserve covers the cells exactly
                if !edge.side() {
                    let first = all.iter().map(|r| r.x).min().unwrap();
                    assert!(plate.right() - first <= reserve_of(p, edge), "{edge:?} {p:?}: the reserve covers the cells");
                }
            }
        }
    }
}
