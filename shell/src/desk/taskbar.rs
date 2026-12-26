// Панель задач режима «стол»: плавающая плашка у нижнего края, слева кнопка запуска, дальше по записи на окно (значок, название,
// метка активного). Щелчок: окно в фокус, активное — свернуть, свёрнутое — вернуть; средняя кнопка закрывает, правая — меню окна.
// Поверхность есть только пока «стол» включён (и настройка deskTaskbar), в покое она ничего не рисует.

use crate::app::{App, SKind, State};
use crate::gfx::{BoxStyle, R};
use crate::icons;
use crate::niri::Win;
use crate::orbitkit::{self, centre};
use crate::ui::{Act, Cur, Ui};
use crate::widgetpanel::{round_fill, round_ring};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};

/// высота плашки, отступ от краёв экрана и всей поверхности (плашка + отступ снизу)
pub const PLATE_H: i32 = 48;
pub const MARGIN: i32 = 8;
pub const TB_H: i32 = PLATE_H + MARGIN;
const PAD: i32 = 6;
const CELL_H: i32 = 36;
const GAP: i32 = 4;
const ICON: i32 = 20;
const MIN_W: i32 = 40;
const MAX_W: i32 = 184;
/// уже этого запись показывает только значок
const ICON_ONLY: i32 = 96;
const LAUNCH_W: i32 = 40;
/// плашка со счётчиком окон группы: высота и кегль числа
const BADGE: i32 = 16;
const BADGE_FONT: u16 = 11;
/// самая низкая запись в боковой панели
const MIN_V: i32 = 28;

/// край экрана с панелью: снизу (по умолчанию), сверху, слева, справа; у бокового края записи — только значки
pub const EDGES: &[(&str, &str)] = &[("bottom", "снизу"), ("top", "сверху"), ("left", "слева"), ("right", "справа")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Bottom,
    Top,
    Left,
    Right,
}

impl Edge {
    pub fn parse(s: &str) -> Edge {
        match s {
            "top" => Edge::Top,
            "left" => Edge::Left,
            "right" => Edge::Right,
            _ => Edge::Bottom,
        }
    }
    pub fn side(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }
}

/// плашка внутри поверхности `w`×`h`: на всю длину края, с отступом MARGIN от края экрана (с трёх других сторон отступ тоже есть)
pub fn plate_rect(edge: Edge, w: i32, h: i32) -> R {
    match edge {
        Edge::Bottom => R::new(MARGIN, 0, (w - 2 * MARGIN).max(0), PLATE_H),
        Edge::Top => R::new(MARGIN, MARGIN, (w - 2 * MARGIN).max(0), PLATE_H),
        Edge::Left => R::new(MARGIN, MARGIN, PLATE_H, (h - 2 * MARGIN).max(0)),
        Edge::Right => R::new(0, MARGIN, PLATE_H, (h - 2 * MARGIN).max(0)),
    }
}

/// место, которое панель берёт у рабочей области: (сверху, справа, снизу, слева)
pub fn reserve(edge: Edge) -> (i32, i32, i32, i32) {
    match edge {
        Edge::Top => (TB_H, 0, 0, 0),
        Edge::Right => (0, TB_H, 0, 0),
        Edge::Bottom => (0, 0, TB_H, 0),
        Edge::Left => (0, 0, 0, TB_H),
    }
}

/// рабочая область монитора размера `size`: весь экран без места бара `bar` (сверху, справа, снизу, слева) и панели задач `tb` (если есть)
pub fn area(size: (i32, i32), bar: (i32, i32, i32, i32), tb: Option<Edge>) -> R {
    let (t, r, b, l) = tb.map(reserve).map_or(bar, |s| (bar.0 + s.0, bar.1 + s.1, bar.2 + s.2, bar.3 + s.3));
    R::new(l, t, (size.0 - l - r).max(0), (size.1 - t - b).max(0))
}

/// кнопка запуска внутри плашки (координаты плашки)
pub fn launch_rect(edge: Edge) -> R {
    if edge.side() {
        R::new((PLATE_H - LAUNCH_W) / 2, PAD, LAUNCH_W, CELL_H)
    } else {
        R::new(PAD, (PLATE_H - CELL_H) / 2, LAUNCH_W, CELL_H)
    }
}

/// клетки у бокового края: столбец значков под кнопкой запуска, высота клетки сжимается, но не ниже MIN_V
#[cfg(test)]
pub fn cells_side(len: i32, n: i32) -> Vec<R> {
    cells_side_at(len, n, 0)
}

/// то же, но первые `lead` px занимает блок закреплённых
pub fn cells_side_at(len: i32, n: i32, lead: i32) -> Vec<R> {
    if n <= 0 {
        return vec![];
    }
    let y0 = PAD + CELL_H + 2 * GAP + lead;
    let avail = (len - y0 - PAD).max(0);
    let each = ((avail - (n - 1) * GAP) / n).clamp(MIN_V, CELL_H);
    let x = (PLATE_H - CELL_H) / 2;
    (0..n).map(|i| R::new(x, y0 + i * (each + GAP), CELL_H, each)).filter(|c| c.bottom() <= len - PAD).collect()
}

/// окна, которые панель показывает на мониторе: окна видимого стола и свёрнутые отсюда, в порядке появления
pub fn entries(st: &State, out: &str) -> Vec<Win> {
    let n = &st.niri;
    let Some(active) = n.active_ws(out).map(|w| w.id) else { return vec![] };
    if !n.desk_on_ws(Some(active)) {
        return vec![];
    }
    let mut v: Vec<Win> = n
        .wins
        .iter()
        .filter(|w| match w.ws.and_then(|i| n.ws.iter().find(|x| x.id == i)) {
            Some(ws) => ws.output == out && (ws.id == active || n.is_min(w)),
            None => false,
        })
        .cloned()
        .collect();
    // a window of a pinned app is that icon's: the pinned block shows it (open mark, count), not a second entry
    let pinned: Vec<String> = pins(st).into_iter().map(|(_, it)| it.id).collect();
    if !pinned.is_empty() {
        v.retain(|w| !pinned.contains(&crate::dock::key_of(&st.apps, w)));
    }
    v.sort_by_key(|w| w.id);
    v
}

/// окна одной программы одной записью: никогда, когда тесно или всегда
pub const GROUPS: &[(&str, &str)] = &[("never", "нет"), ("when-full", "когда тесно"), ("always", "всегда")];

/// записи панели: окна по программам или по одному. В группе первым идёт окно, которое показывает запись: окно в фокусе, иначе самое недавнее.
/// `full` — панель тесна (записи без названий); окна без app-id не склеиваются
pub fn group(wins: &[Win], mode: &str, full: bool) -> Vec<Vec<Win>> {
    let on = mode == "always" || (mode == "when-full" && full);
    let mut out: Vec<Vec<Win>> = vec![];
    for w in wins {
        match out.iter_mut().find(|g| on && !w.app_id.is_empty() && g[0].app_id == w.app_id) {
            Some(g) => g.push(w.clone()),
            None => out.push(vec![w.clone()]),
        }
    }
    for g in out.iter_mut() {
        g.sort_by(|a, b| b.focused.cmp(&a.focused).then(b.ts.partial_cmp(&a.ts).unwrap_or(std::cmp::Ordering::Equal)).then(a.id.cmp(&b.id)));
    }
    out
}

/// какое окно группы выйдет вперёд по щелчку: если в группе нет окна в фокусе — первое (самое недавнее), иначе следующее после него
/// по кругу; когда окно одно в фокусе и остальных нет — оно же (свернётся)
pub fn next_in_group(grp: &[Win], n: &crate::niri::Niri) -> u64 {
    match grp.iter().position(|w| w.focused && !n.is_min(w)) {
        Some(i) => grp[(i + 1) % grp.len()].id,
        None => grp[0].id,
    }
}

/// клавиатурный обход: индекс следующей записи (cur — запись в фокусе, n — сколько записей, dir — 1 вперёд или -1 назад)
pub fn walk_index(cur: Option<usize>, n: usize, dir: i32) -> usize {
    match cur {
        Some(i) => (i as i32 + dir).rem_euclid(n.max(1) as i32) as usize,
        None if dir > 0 => 0,
        None => n.saturating_sub(1),
    }
}

/// the key of an entry for the followers (glide, active and hover fills): a group is one entry per program, a window on its own is its own entry.
/// Two entries sharing a key would pull one follower to two targets, and the value would depend on the time between two frames
fn entry_key(grp: &[Win]) -> u64 {
    let win = &grp[0];
    if grp.len() > 1 {
        crate::listfx::key_of(&win.app_id)
    } else {
        crate::listfx::key_of(&format!("{}\u{1}{}", win.app_id, win.id))
    }
}

/// записи панели монитора `out` с учётом настройки группировки; `len` — длина плашки вдоль края
pub fn groups(st: &State, out: &str, len: i32) -> Vec<Vec<Win>> {
    let wins = entries(st, out);
    let edge = Edge::parse(&st.set.desk_taskbar_edge);
    let side = edge.side();
    // правый край (трей, часы) занимает место, записям остаётся остальное
    let len = len - super::tray::reserve(st, edge);
    let lead = lead_of(pins(st).len());
    let full = side || !st.set.desk_task_labels || cells_at(len, wins.len() as i32, lead, true).first().is_none_or(|c| c.w < ICON_ONLY);
    group(&wins, &st.set.desk_group, full)
}

/// клетки записей слева направо внутри плашки шириной `w`: n штук, ширина одинаковая, не уже MIN_W и не шире MAX_W
#[cfg(test)]
pub fn cells(w: i32, n: i32) -> Vec<R> {
    cells_at(w, n, 0, true)
}

/// то же, но первые `lead` px занимает блок закреплённых; без названий (`labels` false) записи узкие, одни значки
pub fn cells_at(w: i32, n: i32, lead: i32, labels: bool) -> Vec<R> {
    if n <= 0 {
        return vec![];
    }
    let x0 = PAD + LAUNCH_W + 2 * GAP + lead;
    let avail = (w - x0 - PAD).max(0);
    let each = ((avail - (n - 1) * GAP) / n).clamp(MIN_W, if labels { MAX_W } else { MIN_W });
    let y = (PLATE_H - CELL_H) / 2;
    (0..n).map(|i| R::new(x0 + i * (each + GAP), y, each, CELL_H)).filter(|c| c.right() <= w - PAD).collect()
}

/// закреплённые программы дока на панели: (номер в `dock::items`, запись); пусто, когда док живёт сам по себе (desk/place.rs)
pub fn pins(st: &State) -> Vec<(usize, crate::dock::Item)> {
    if !super::place::pins_in_taskbar(&st.set) {
        return vec![];
    }
    crate::dock::items(st).into_iter().enumerate().filter(|(_, it)| it.pinned).collect()
}

/// сколько места блок закреплённых берёт вдоль панели: клетка со значком на каждую и просвет перед записями окон
pub fn lead_of(n: usize) -> i32 {
    if n == 0 { 0 } else { n as i32 * (CELL_H + GAP) + 2 * GAP }
}

/// клетка закреплённой `k` внутри плашки `plate`
pub fn pin_cell(plate: R, edge: Edge, k: usize) -> R {
    let step = k as i32 * (CELL_H + GAP);
    if edge.side() {
        R::new(plate.x + (PLATE_H - CELL_H) / 2, plate.y + PAD + CELL_H + 2 * GAP + step, CELL_H, CELL_H)
    } else {
        R::new(plate.x + PAD + LAUNCH_W + 2 * GAP + step, plate.y + (PLATE_H - CELL_H) / 2, CELL_H, CELL_H)
    }
}

/// закреплённые: значок, метка «открыто» и «в фокусе», число окон; щелчок запускает или показывает окно (как в доке)
fn draw_pins(ui: &mut Ui, st: &State, plate: R, edge: Edge, items: &[(usize, crate::dock::Item)]) {
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let accent = if orbitkit::on(st) { roles.accent } else { ui.t.red };
    for (k, (di, it)) in items.iter().enumerate() {
        let c = pin_cell(plate, edge, k);
        let active = it.wins.iter().any(|w| w.focused && !st.niri.is_min(w));
        let hot = ui.hover(c);
        if active {
            round_fill(ui, c, tk.radii.sm, accent.alpha(0.14));
            round_ring(ui, c, tk.radii.sm, 1, accent.alpha(0.32));
        } else if hot {
            round_fill(ui, c, tk.radii.sm, tk.surface_hover.alpha(0.9));
        }
        let ip = centre(c, ICON, ICON);
        ui.app_icon(&it.icon, ip.x, ip.y, ICON, 1.0);
        if !it.wins.is_empty() {
            let (mw, col) = if active { (16, accent) } else { (6, roles.text_sub.alpha(0.55)) };
            let m = match edge {
                Edge::Left => R::new(plate.x + 2, c.y + (c.h - mw) / 2, 3, mw),
                Edge::Right => R::new(plate.right() - 5, c.y + (c.h - mw) / 2, 3, mw),
                _ => R::new(c.x + (c.w - mw) / 2, c.bottom() - 4, mw, 3),
            };
            round_fill(ui, m, 1, col);
        }
        if it.wins.len() > 1 {
            let n = it.wins.len().min(99).to_string();
            let bw = BADGE + 7 * (n.len() as i32 - 1);
            let b = R::new(ip.x + ICON - 9, ip.y - 7, bw, BADGE);
            round_fill(ui, R::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2), BADGE / 2 + 1, roles.surface);
            round_fill(ui, b, BADGE / 2, accent);
            ui.text_center(neri_px::font::px(BADGE_FONT), b, &n, tk.on_accent);
        }
        ui.note(neri_px::a11y::Role::Button, &it.name, "", c, false, active, true, 0.0);
        ui.zone(c, Act::TbPin(*di), Cur::Pointer);
    }
}

pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, _h: i32) {
    let orbit = orbitkit::on(st);
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let edge = Edge::parse(&st.set.desk_taskbar_edge);
    let plate = plate_rect(edge, w, _h);
    let rad = tk.radii.lg.min(PLATE_H / 2);
    if orbit {
        let own = orbitkit::Own { radius: rad, alpha: 0.0, border: -1, shadow: -1, blur: st.set.blur_on(), room: MARGIN };
        orbitkit::plate(ui, st, plate, neri_px::tokens::Plate::Bar, &own);
    } else {
        ui.cv.pxbox(plate, &BoxStyle::new(ui.t.panel, ui.t.border).bevel(true));
    }
    let accent = if orbit { roles.accent } else { ui.t.red };
    let inner = R::new(plate.x, plate.y, plate.w, plate.h);
    // кнопка запуска
    let lr = launch_rect(edge);
    let l = R::new(inner.x + lr.x, inner.y + lr.y, lr.w, lr.h);
    let hot = ui.hover(l);
    if hot {
        round_fill(ui, l, tk.radii.sm, tk.surface_hover.alpha(0.9));
    }
    orbitkit::glyph(ui, "grid", l, 18, if hot { roles.text } else { roles.text_sub });
    ui.note(neri_px::a11y::Role::Button, "все программы", "", l, false, false, true, 0.0);
    ui.zone(l, Act::TbStart, Cur::Pointer);
    // записи
    let side = edge.side();
    let gs = groups(st, out, if side { plate.h } else { plate.w });
    let tw = super::tray::reserve(st, edge);
    let pin_items = pins(st);
    let lead = lead_of(pin_items.len());
    draw_pins(ui, st, plate, edge, &pin_items);
    let cs = if side { cells_side_at(plate.h - tw, gs.len() as i32, lead) } else { cells_at(plate.w - tw, gs.len() as i32, lead, st.set.desk_task_labels) };
    // entries come, go and swap places: each glides to its cell, a new one fades up, and the fills of the active and the hovered entry follow
    // their state over the shared tokens (listfx; one language with the dock)
    let fxm = orbitkit::motion(st, "windows", neri_px::motion::Group::Panel);
    let gp = neri_px::motion::Group::Panel;
    if orbit {
        crate::listfx::begin(crate::listfx::SLOT_TASKS);
    }
    for (grp, c) in gs.iter().zip(cs) {
        let win = &grp[0];
        let mut c = R::new(c.x + plate.x, c.y + plate.y, c.w, c.h);
        // a group is one entry per program; a window on its own is its own entry (two windows of one program must not share a follower)
        let key = entry_key(grp);
        let was_op = ui.cv.opacity;
        if orbit {
            let f = crate::listfx::row(crate::listfx::SLOT_TASKS, key, c.w, &fxm, gp);
            let pos = crate::listfx::glide(
                (key as i32, crate::listfx::ns::TASKS),
                if side { c.y } else { c.x } as f32,
                &fxm,
                gp,
                &mut ui.anim,
            )
            .round() as i32;
            if side {
                c.y = pos;
            } else {
                c.x = pos;
            }
            ui.cv.opacity = was_op * f.alpha;
            ui.anim |= f.alpha < 1.0;
        }
        let min = grp.iter().all(|g| st.niri.is_min(g));
        let active = grp.iter().any(|g| g.focused && !st.niri.is_min(g));
        let hot = ui.hover(c);
        if orbit {
            let (ak, ar) = neri_px::motion::follow_hover(
                (key as i32, crate::listfx::ns::TASKS + 1),
                if active { 1.0 } else { 0.0 },
            );
            let (hk, hr) = neri_px::motion::follow_hover(
                (key as i32, crate::listfx::ns::TASKS + 2),
                if hot && !active { 1.0 } else { 0.0 },
            );
            ui.anim |= ar || hr;
            if hk > 0.0 {
                round_fill(ui, c, tk.radii.sm, tk.surface_hover.alpha(0.9 * hk));
            }
            if ak > 0.0 {
                round_fill(ui, c, tk.radii.sm, accent.alpha(0.14 * ak));
                round_ring(ui, c, tk.radii.sm, 1, accent.alpha(0.32 * ak));
            }
        } else if active {
            round_fill(ui, c, tk.radii.sm, accent.alpha(0.14));
            round_ring(ui, c, tk.radii.sm, 1, accent.alpha(0.32));
        } else if hot {
            round_fill(ui, c, tk.radii.sm, tk.surface_hover.alpha(0.9));
        }
        let icon = icons::icon_for(&st.apps, &win.app_id);
        let wide = !side && c.w >= ICON_ONLY && st.set.desk_task_labels;
        let ir = if wide { R::new(c.x + 10, c.y, ICON, c.h) } else { c };
        let ip = centre(ir, ICON, ICON);
        ui.app_icon(&icon, ip.x, ip.y, ICON, if min { 0.45 } else { 1.0 });
        if wide {
            let name = if win.title.is_empty() { win.app_id.clone() } else { win.title.clone() };
            let tx = c.x + 10 + ICON + 8;
            ui.text_in(orbitkit::small(), R::new(tx, c.y, c.right() - tx - 8, c.h), &name, if active { roles.text } else if min { roles.text_sub.alpha(0.7) } else { roles.text_sub });
        }
        // метка под записью: у активного длинная акцентная, у остальных короткая и тихая; зовущее окно — тёплая точка
        let (mw, col) = if active { (16, accent) } else { (6, roles.text_sub.alpha(if min { 0.25 } else { 0.55 })) };
        let m = if !side {
            R::new(c.x + (c.w - mw) / 2, c.bottom() - 4, mw, 3)
        } else if edge == Edge::Left {
            R::new(plate.x + 2, c.y + (c.h - mw) / 2, 3, mw)
        } else {
            R::new(plate.right() - 5, c.y + (c.h - mw) / 2, 3, mw)
        };
        round_fill(ui, m, 1, col);
        if grp.len() > 1 {
            // сколько окон в записи: маленькая плашка с числом у значка
            let n = grp.len().min(99).to_string();
            let bw = BADGE + 7 * (n.len() as i32 - 1);
            let b = R::new(ip.x + ICON - 9, ip.y - 7, bw, BADGE);
            round_fill(ui, R::new(b.x - 1, b.y - 1, b.w + 2, b.h + 2), BADGE / 2 + 1, roles.surface);
            round_fill(ui, b, BADGE / 2, accent);
            ui.text_center(neri_px::font::px(BADGE_FONT), b, &n, tk.on_accent);
        }
        if grp.iter().any(|g| g.urgent) {
            round_fill(ui, R::new(c.right() - if side { 9 } else { 12 }, c.y + 6, 6, 6), 3, roles.warning);
        }
        let label = if win.title.is_empty() { &win.app_id } else { &win.title };
        ui.note(neri_px::a11y::Role::Button, label, "", c, false, active, true, 0.0);
        ui.zone(c, Act::TbWin(win.id), Cur::Pointer);
        ui.cv.opacity = was_op;
    }
    if orbit {
        crate::listfx::end(crate::listfx::SLOT_TASKS, &fxm, gp, &mut ui.anim);
    }
    super::tray::draw(ui, st, plate, edge);
}

impl App {
    /// поверхности панели на мониторах: есть, пока «стол» включён и панель не выключена
    pub fn sync_taskbar(&mut self) {
        let on = self.st.niri.desk_any() && self.st.set.desk_taskbar && !self.st.locked;
        let outs = self.output_names();
        for id in self.find(&SKind::Taskbar) {
            let keep = on && self.surfs.get(&id).is_some_and(|s| outs.contains(&s.output) && self.out_is_desk(&s.output));
            if !keep {
                self.destroy(id);
            }
        }
        if !on {
            self.tbhover_close();
            return;
        }
        for out in outs {
            if self.find_on(&SKind::Taskbar, &out).is_none() && self.out_is_desk(&out) {
                let (anchor, size) = match Edge::parse(&self.st.set.desk_taskbar_edge) {
                    Edge::Bottom => (Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, TB_H)),
                    Edge::Top => (Anchor::TOP | Anchor::LEFT | Anchor::RIGHT, (0, TB_H)),
                    Edge::Left => (Anchor::LEFT | Anchor::TOP | Anchor::BOTTOM, (TB_H, 0)),
                    Edge::Right => (Anchor::RIGHT | Anchor::TOP | Anchor::BOTTOM, (TB_H, 0)),
                };
                self.mk(SKind::Taskbar, &out, Layer::Top, "neri-taskbar", anchor, size, (0, 0, 0, 0), TB_H, KeyboardInteractivity::None);
            }
        }
    }

    /// Super+Alt+стрелки: следующее окно в порядке панели (свёрнутое возвращается); только на столе «стол»
    pub fn taskbar_walk(&mut self, dir: i32) {
        let out = self.focus_out();
        let (ow, oh) = self.output_size(&out);
        let len = if Edge::parse(&self.st.set.desk_taskbar_edge).side() { oh } else { ow } - 2 * MARGIN;
        let gs = groups(&self.st, &out, len);
        if gs.is_empty() || !self.st.set.desk_taskbar {
            return;
        }
        let cur = gs.iter().position(|g| g.iter().any(|w| w.focused && !self.st.niri.is_min(w)));
        let id = gs[walk_index(cur, gs.len(), dir)][0].id;
        self.st.niri.toggle_minimize_or_focus(id);
    }

    /// край сменили: поверхности пересоздаются (якорь слоя после создания не меняется надёжно)
    pub fn resync_taskbar(&mut self) {
        for id in self.find(&SKind::Taskbar) {
            self.destroy(id);
        }
        self.sync_taskbar();
    }

    /// на видимом столе монитора включён «стол» (панель задач нужна только там)
    pub fn out_is_desk(&self, out: &str) -> bool {
        super::place::out_desk(&self.st, out)
    }

    /// щелчок по записи: левая — в фокус / свернуть / вернуть, средняя — закрыть, правая — меню окна
    pub fn taskbar_click(&mut self, id: u64, button: u32, out: &str, x: i32, y: i32) {
        self.tbhover_close();
        const RMB: u32 = 0x111;
        const MMB: u32 = 0x112;
        // запись может быть группой окон одной программы: щелчок идёт по кругу, средняя кнопка закрывает окно записи
        let (ow, oh) = self.output_size(out);
        let len = if Edge::parse(&self.st.set.desk_taskbar_edge).side() { oh } else { ow } - 2 * MARGIN;
        let grp = groups(&self.st, out, len).into_iter().find(|g| g.iter().any(|w| w.id == id)).unwrap_or_default();
        match button {
            RMB => self.open_window_menu(id, out, x, y - 8),
            MMB => self.st.niri.close_window(id),
            _ if grp.len() > 1 => {
                let next = next_in_group(&grp, &self.st.niri);
                self.st.niri.toggle_minimize_or_focus(next);
            }
            _ => self.st.niri.toggle_minimize(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_a_key_of_its_own_even_for_windows_of_one_program() {
        let wins: Vec<Win> = (0..40).map(|i| Win { id: i + 1, app_id: ["kitty", "firefox", "mpv"][i as usize % 3].into(), ..Default::default() }).collect();
        let keys: std::collections::BTreeSet<u64> = wins.iter().map(|w| entry_key(std::slice::from_ref(w))).collect();
        assert_eq!(keys.len(), wins.len(), "no two windows share a follower");
        let k32: std::collections::BTreeSet<i32> = wins.iter().map(|w| entry_key(std::slice::from_ref(w)) as i32).collect();
        assert_eq!(k32.len(), wins.len(), "and the 32 bits the followers use stay apart too");
        // a group is one entry whoever is in front
        let a = [wins[0].clone(), wins[3].clone()];
        let b = [wins[3].clone(), wins[0].clone()];
        assert_eq!(entry_key(&a), entry_key(&b));
    }

    #[test]
    fn cells_are_equal_in_a_row_inside_the_plate() {
        for w in [400, 800, 1280, 1904, 3824] {
            for n in [1, 2, 5, 9, 14, 30] {
                let cs = cells(w, n);
                assert!(!cs.is_empty());
                for c in &cs {
                    assert!(c.x >= PAD + LAUNCH_W && c.right() <= w - PAD, "inside the plate (w {w}, n {n})");
                    assert_eq!(c.w, cs[0].w, "equal width");
                    assert_eq!(c.y * 2 + c.h, PLATE_H, "centred vertically");
                }
                for p in cs.windows(2) {
                    assert_eq!(p[1].x - p[0].right(), GAP, "equal gaps");
                }
                assert!(cs[0].w >= MIN_W && cs[0].w <= MAX_W);
            }
        }
    }

    fn w(id: u64, app: &str, focused: bool, ts: f64) -> Win {
        Win { id, app_id: app.into(), focused, ts, ..Default::default() }
    }

    #[test]
    fn grouping_follows_the_mode_and_keeps_the_app_order() {
        let v = vec![w(1, "kitty", false, 1.0), w(2, "firefox", false, 2.0), w(3, "kitty", true, 3.0), w(4, "", false, 4.0), w(5, "", false, 5.0), w(6, "kitty", false, 9.0)];
        assert_eq!(group(&v, "never", true).len(), 6, "never: one entry per window");
        assert_eq!(group(&v, "when-full", false).len(), 6, "when-full with room: still one per window");
        let g = group(&v, "when-full", true);
        assert_eq!(g.len(), 4, "kitty x3 together, firefox, two windows without an app id apart");
        assert_eq!(g[0].iter().map(|x| x.id).collect::<Vec<_>>(), [3, 6, 1], "the focused window first, then the most recent");
        assert_eq!(g[1][0].id, 2);
        assert_eq!(group(&v, "always", false).len(), 4);
    }

    #[test]
    fn a_click_walks_the_group_round_and_round() {
        let n = crate::niri::Niri::default();
        let g = vec![w(3, "k", true, 3.0), w(6, "k", false, 2.0), w(1, "k", false, 1.0)];
        assert_eq!(next_in_group(&g, &n), 6, "the focused one is first: the next comes forward");
        let g = vec![w(6, "k", false, 2.0), w(1, "k", false, 1.0)];
        assert_eq!(next_in_group(&g, &n), 6, "none focused: the most recent");
    }

    #[test]
    fn every_output_has_its_own_work_area_around_its_own_taskbar() {
        // два монитора разного размера: у каждого своя панель на своём краю, области не зависят друг от друга
        let a = area((1920, 1080), (40, 0, 0, 0), Some(Edge::Bottom));
        let b = area((2560, 1440), (0, 0, 0, 0), Some(Edge::Left));
        assert_eq!((a.x, a.y, a.w, a.h), (0, 40, 1920, 1080 - 40 - TB_H));
        assert_eq!((b.x, b.y, b.w, b.h), (TB_H, 0, 2560 - TB_H, 1440));
        assert_eq!(area((1920, 1080), (40, 0, 0, 0), None), R::new(0, 40, 1920, 1040), "no taskbar: only the bar is taken");
        for e in [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left] {
            let r = area((1280, 720), (0, 0, 0, 0), Some(e));
            assert_eq!(r.w * r.h, if e.side() { (1280 - TB_H) * 720 } else { 1280 * (720 - TB_H) });
            // every snap zone of that area stays inside it
            for z in [super::super::snap::Zone::Left, super::super::snap::Zone::Right, super::super::snap::Zone::Max, super::super::snap::Zone::TopLeft, super::super::snap::Zone::BottomRight] {
                let zr = super::super::snap::zone_rect(r, z, 8);
                assert!(zr.x >= r.x && zr.y >= r.y && zr.right() <= r.right() && zr.bottom() <= r.bottom(), "{z:?} on {e:?}");
            }
        }
    }

    /// следующее окно при обходе панели клавишами: из окна в фокусе вперёд или назад по кругу; без фокуса — первое или последнее
    #[test]
    fn the_keyboard_walk_goes_round() {
        assert_eq!(walk_index(Some(0), 3, 1), 1);
        assert_eq!(walk_index(Some(2), 3, 1), 0);
        assert_eq!(walk_index(Some(0), 3, -1), 2);
        assert_eq!(walk_index(None, 3, 1), 0);
        assert_eq!(walk_index(None, 3, -1), 2);
        assert_eq!(walk_index(Some(0), 1, 1), 0);
    }

    #[test]
    fn side_cells_stack_below_the_launcher_inside_the_plate() {
        for len in [300, 700, 1040, 2100] {
            for n in [1, 4, 9, 30] {
                let cs = cells_side(len, n);
                assert!(!cs.is_empty());
                let l = launch_rect(Edge::Left);
                for c in &cs {
                    assert!(c.y >= l.bottom() && c.bottom() <= len - PAD, "inside the plate (len {len}, n {n})");
                    assert!(c.x >= 0 && c.right() <= PLATE_H, "inside the plate width");
                    assert_eq!(c.h, cs[0].h);
                }
                for p in cs.windows(2) {
                    assert_eq!(p[1].y - p[0].bottom(), GAP);
                }
                assert!(cs[0].h >= MIN_V && cs[0].h <= CELL_H);
            }
        }
    }

    #[test]
    fn the_plate_sits_on_its_edge_with_the_margin_around() {
        let (w, h) = (1000, 700);
        assert_eq!(plate_rect(Edge::Bottom, w, TB_H).bottom() + MARGIN, TB_H);
        assert_eq!(plate_rect(Edge::Top, w, TB_H).y, MARGIN);
        assert_eq!(plate_rect(Edge::Left, TB_H, h).x, MARGIN);
        assert_eq!(plate_rect(Edge::Right, TB_H, h).right() + MARGIN, TB_H);
        for e in [Edge::Left, Edge::Right] {
            let r = plate_rect(e, TB_H, h);
            assert_eq!((r.y, r.bottom()), (MARGIN, h - MARGIN));
            assert_eq!(r.w, PLATE_H);
        }
        assert_eq!(Edge::parse("nonsense"), Edge::Bottom);
        assert!(EDGES.iter().all(|(k, _)| Edge::parse(k).side() == (*k == "left" || *k == "right")));
    }

    #[test]
    fn a_few_windows_get_wide_cells_and_many_get_icons() {
        assert!(cells(1904, 3)[0].w >= ICON_ONLY);
        assert!(cells(1904, 30)[0].w < ICON_ONLY);
    }
}
