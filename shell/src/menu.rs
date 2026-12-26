// Пиксельное меню у курсора: меню трея (dbusmenu, по уровням), меню окна (свернуть,
// во весь экран, плавающим, поверх всех…), меню виджета в режиме расстановки.

use crate::app::{App, SKind, State};
use crate::font::{Fonts, PX};
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::WaylandSurface;

#[derive(Clone, Debug, PartialEq)]
pub enum MAct {
    Win(u64, &'static str),
    Tray(String, String, i32),
    Widget(u32, &'static str, String),
    WidgetDel(u32),
    Dock(&'static str, &'static str),
    /// пункт меню значка рабочего стола: действие и имя файла (desk/icons.rs)
    Icon(&'static str, String),
    /// открыть вкладку настроек («настроить это»: правый щелчок по доку)
    Tab(&'static str),
    /// режим правки стола
    Edit,
    /// отложить уведомление на столько секунд (меню у кнопки «часы»)
    Snooze(u32, u64),
}

#[derive(Clone, Debug, Default)]
pub struct MItem {
    pub label: String,
    pub icon: String,
    pub check: Option<bool>,
    pub enabled: bool,
    pub sep: bool,
    pub danger: bool,
    pub act: Option<MAct>,
    pub children: Vec<MItem>,
}

impl MItem {
    pub fn new(label: &str, icon: &str, act: MAct) -> MItem {
        MItem { label: label.into(), icon: icon.into(), enabled: true, act: Some(act), ..Default::default() }
    }
    pub fn sep() -> MItem {
        MItem { sep: true, ..Default::default() }
    }
    pub fn check(mut self, on: bool) -> MItem {
        self.check = Some(on);
        self
    }
    pub fn danger(mut self) -> MItem {
        self.danger = true;
        self
    }
    pub fn sub(label: &str, icon: &str, children: Vec<MItem>) -> MItem {
        MItem { label: label.into(), icon: icon.into(), enabled: true, children, ..Default::default() }
    }
}

pub struct MenuState {
    pub output: String,
    pub x: i32,
    pub y: i32,
    pub stack: Vec<(String, Vec<MItem>)>,
    pub cur: Option<usize>,
    /// с какой строки уходили на каждый подуровень: «назад» возвращает выбор на неё (Y5)
    pub came_from: Vec<Option<usize>>,
}

impl MenuState {
    pub fn new(output: &str, x: i32, y: i32, title: &str, items: Vec<MItem>) -> MenuState {
        MenuState { output: output.into(), x, y, stack: vec![(title.into(), items)], cur: None, came_from: vec![] }
    }
    fn top(&self) -> &(String, Vec<MItem>) {
        self.stack.last().unwrap()
    }
    /// строки меню: «назад» на подуровнях
    /// назад на уровень выше: выбор — на строке, с которой сюда пришли
    pub fn back(&mut self) {
        if self.stack.len() > 1 {
            self.stack.pop();
            self.cur = self.came_from.pop().flatten();
        }
    }
    /// на подуровень строки i
    pub fn enter(&mut self, i: usize, label: String, children: Vec<MItem>) {
        self.came_from.push(Some(i));
        self.stack.push((label, children));
        // клавиатура: сразу на первую строку подуровня после «назад»
        self.cur = None;
    }
    fn rows(&self) -> Vec<MItem> {
        let mut v = vec![];
        if self.stack.len() > 1 {
            v.push(MItem { label: "назад".into(), icon: "up".into(), enabled: true, ..Default::default() });
        }
        v.extend(self.top().1.iter().cloned());
        v
    }
}

const W_MIN: i32 = 230;

/// the height of a menu row: 22 in the pixel looks, the row floor of the Orbit look
pub const ROW_H: i32 = 22;
pub const ORBIT_ROW_H: i32 = 32;

pub fn size(m: &MenuState, f: &mut Fonts, orbit: bool) -> (i32, i32) {
    let rows = m.rows();
    let mut w = W_MIN;
    for r in &rows {
        w = w.max(f.width(PX, crate::i18n::tr(&r.label)) + if orbit { 76 } else { 60 });
    }
    let mut h = 8 + if m.top().0.is_empty() { 0 } else if orbit { 24 } else { 20 };
    for r in &rows {
        h += if r.sep { 7 } else if orbit { ORBIT_ROW_H } else { ROW_H };
    }
    (w.min(420) + 4, h + 4)
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let Some(m) = &st.menu else { return };
    let fr = R::new(0, 0, w - 4, h - 8);
    let orbit = crate::popkit::on(st);
    if !crate::bar::follow_plate(ui, st, fr) {
        if orbit {
            crate::popkit::plate_of(ui, st, fr, neri_px::tokens::Plate::Popup);
        } else {
            ui.cv.pxbox(fr, &BoxStyle::new(t.panel, t.red).shadow(4));
        }
    }
    ui.zone(fr, Act::Block, Cur::Default);
    if orbit {
        return orbit_rows(ui, st, m, fr);
    }
    let mut y = 4;
    let title = &m.top().0;
    if !title.is_empty() {
        ui.text_in(PX, R::new(10, y, fr.w - 20, 20), title, t.red);
        y += 20;
    }
    for (i, it) in m.rows().iter().enumerate() {
        if it.sep {
            ui.cv.fill(R::new(8, y + 3, fr.w - 16, 1), t.border);
            y += 7;
            continue;
        }
        let r = R::new(4, y, fr.w - 8, 22);
        let hov = it.enabled && (ui.hover(r) || m.cur == Some(i));
        if hov {
            ui.cv.fill(r, if it.danger { t.blood } else { t.surface_hi });
        }
        let ic = R::new(r.x + 6, r.y, 14, r.h);
        if let Some(on) = it.check {
            // флажок: квадрат с «лампочкой» (px.rs toggle)
            let b = R::new(ic.x + 1, r.cy() - 6, 12, 12);
            ui.cv.pxbox(b, &BoxStyle::new(t.code_bg, t.border));
            if on {
                ui.cv.fill(R::new(b.x + 3, b.y + 3, 6, 6), t.ember);
            }
        } else if !it.icon.is_empty() {
            if crate::gfx::icon7(&it.icon).is_some() {
                ui.cv.icon_in(&it.icon, ic, 2, if it.danger { t.ember } else { t.text_dim });
            } else {
                let name = it.icon.clone();
                ui.app_icon(&name, ic.x - 1, r.cy() - 8, 16, 1.0);
            }
        }
        let c = if !it.enabled { t.text_faint } else if hov { t.text_hi } else { t.text };
        ui.text_in(PX, R::new(r.x + 28, r.y, r.w - 46, r.h), &it.label, c);
        if !it.children.is_empty() {
            ui.cv.icon("right", r.right() - 16, r.cy() - 3, 1, t.text_dim);
        }
        if it.enabled {
            ui.zone(r, if i == 0 && m.stack.len() > 1 { Act::MenuBack } else { Act::Menu(i) }, Cur::Pointer);
        }
        y += 22;
    }
}

/// the rows of a menu in the Orbit look: a caption for the title, rounded hover cards, a small switch for the check, line icons
fn orbit_rows(ui: &mut Ui, st: &State, m: &MenuState, fr: R) {
    let k = crate::popkit::tokens(ui, &st.set);
    let c = k.roles;
    let mut y = 4;
    let title = &m.top().0;
    if !title.is_empty() {
        crate::popkit::caption(ui, st, 12, y + 2, fr.w - 24, title);
        y += 24;
    }
    for (i, it) in m.rows().iter().enumerate() {
        if it.sep {
            ui.cv.fill(R::new(10, y + 3, fr.w - 20, 1), k.border.soft);
            y += 7;
            continue;
        }
        let r = R::new(4, y, fr.w - 8, ORBIT_ROW_H);
        let kb = m.cur == Some(i);
        let hv = crate::popkit::hot(ui, st, r, it.enabled);
        let rad = k.radii.md.min(r.h / 2);
        let base = if it.danger { c.error.alpha(0.22) } else { k.glass.card_hover };
        let a = if kb || hv.1 { 1.0 } else { hv.0 };
        if a > 0.0 {
            crate::popkit::fill(ui, r, rad, base.alpha(base.a() as f32 / 255.0 * a));
        }
        let ic = R::new(r.x + 6, r.y, 20, r.h);
        // a soft round tile under a line icon: the rows read as a set of small cards, like the cards of the bar's drop
        if it.check.is_none() && !it.icon.is_empty() && neri_px::vicon::has(&it.icon) {
            let tile = R::new(ic.x - 2, r.y + (r.h - 24) / 2, 24, 24);
            crate::popkit::fill(ui, tile, 12, if it.danger { c.error.alpha(0.16) } else { c.accent.alpha(0.14) });
        }
        let ink = if !it.enabled { c.text_sub } else if it.danger { crate::popkit::safe(ui, st, c.error) } else { c.text };
        if let Some(on) = it.check {
            let b = R::new(ic.x + 2, r.y + neri_px::vicon::centre(r.h, 16), 16, 16);
            crate::popkit::fill(ui, b, 5, if on { c.accent } else { k.glass.card_active });
            if on {
                crate::popkit::icon_in(ui, "check", b, 12, k.on_accent);
            }
        } else if !it.icon.is_empty() {
            if neri_px::vicon::has(&it.icon) {
                let icon_ink = if it.enabled && !it.danger { crate::popkit::safe(ui, st, c.accent) } else { ink };
                crate::popkit::icon_in(ui, &it.icon, ic, neri_px::tokens::size::GLYPH, icon_ink);
            } else if crate::gfx::icon7(&it.icon).is_some() {
                ui.cv.icon_in(&it.icon, ic, 2, ink);
            } else {
                let name = it.icon.clone();
                ui.app_icon(&name, ic.x, r.y + neri_px::vicon::centre(r.h, 16), 16, 1.0);
            }
        }
        ui.text_in(PX, R::new(r.x + 34, r.y, r.w - 56, r.h), &it.label, ink);
        if !it.children.is_empty() {
            crate::popkit::icon_in(ui, "right", R::new(r.right() - 26, r.y, 20, r.h), neri_px::tokens::size::GLYPH, c.text_sub);
        }
        if it.enabled {
            ui.zone(r, if i == 0 && m.stack.len() > 1 { Act::MenuBack } else { Act::Menu(i) }, Cur::Pointer);
        }
        y += ORBIT_ROW_H;
    }
}

impl App {
    pub fn menu_pick(&mut self, i: usize) {
        let Some(m) = self.st.menu.as_mut() else { return };
        let rows = m.rows();
        let Some(it) = rows.get(i).cloned() else { return };
        if m.stack.len() > 1 && i == 0 {
            m.back();
            self.resize_menu();
            return;
        }
        if !it.children.is_empty() {
            m.enter(i, it.label.clone(), it.children.clone());
            self.resize_menu();
            return;
        }
        let act = it.act.clone();
        self.close_menu();
        if let Some(a) = act {
            self.menu_act(a);
        }
    }

    fn resize_menu(&mut self) {
        let Some(m) = &self.st.menu else { return };
        let (w, h) = size(m, &mut self.res.fonts, crate::popkit::on(&self.st));
        for s in self.surfs.values_mut() {
            if s.kind == SKind::Menu && !s.closing {
                s.layer.set_size(w as u32, (h + 4) as u32);
                s.layer.commit();
                s.dirty = true;
            }
        }
    }

    pub fn menu_act(&mut self, a: MAct) {
        match a {
            MAct::Win(id, op) => self.window_op(id, op),
            MAct::Tray(svc, path, item) => {
                crate::dbus::tray_menu_click(&svc, &path, item);
                // пункт выбран из меню во всплывашке трея — закрыть и её
                if self.st.popup_is("tray") {
                    self.close_popup();
                }
            }
            MAct::Widget(id, "save-design", _) => self.save_widget_design(id),
            MAct::Widget(_, "edit", _) => self.set_editing(true),
            MAct::Widget(id, "reset", _) => {
                // на место: ещё не ставленный виджет (-1, -1) занимает первое свободное место слева
                if let Some(w) = self.st.set.widget_mut(id) {
                    w.x = -1;
                    w.y = -1;
                    w.fx = -1.0;
                    w.fy = -1.0;
                }
                self.settings_changed();
            }
            MAct::Widget(id, key, val) => {
                if let Some(w) = self.st.set.widget_mut(id) {
                    crate::widgets::set_opt(w, key, &val);
                }
                self.widgets_changed();
            }
            MAct::Dock(id, op) => self.dock_op(id, op),
            MAct::Icon(op, name) => self.dico_op(op, &name),
            MAct::Tab(t) => self.open_settings_tab(t),
            MAct::Snooze(id, secs) => self.notif_snooze(id, secs),
            MAct::Edit => {
                self.close_popup();
                self.set_editing(true);
            }
            MAct::WidgetDel(id) => {
                self.st.set.widgets.retain(|w| w.id != id);
                self.settings_changed();
            }
        }
    }

    pub fn menu_key(&mut self, e: &KeyEvent) {
        let Some(m) = self.st.menu.as_mut() else { return };
        let rows = m.rows();
        let n = rows.len();
        let ok = |i: usize| !rows[i].sep && rows[i].enabled;
        match e.keysym {
            // Esc: на подуровне — назад, на верхнем — закрыть
            Keysym::Escape if m.stack.len() > 1 => {
                m.back();
                self.resize_menu();
            }
            Keysym::Escape => self.close_menu(),
            Keysym::Home | Keysym::End => {
                let it: Vec<usize> = (0..n).filter(|&i| ok(i)).collect();
                m.cur = if e.keysym == Keysym::Home { it.first().copied() } else { it.last().copied() };
            }
            Keysym::Down | Keysym::Up => {
                let mut i = m.cur.unwrap_or(if e.keysym == Keysym::Down { n - 1 } else { 0 });
                for _ in 0..n {
                    i = if e.keysym == Keysym::Down { (i + 1) % n } else { (i + n - 1) % n };
                    if ok(i) {
                        break;
                    }
                }
                m.cur = Some(i);
            }
            Keysym::Return | Keysym::KP_Enter | Keysym::Right => {
                if let Some(c) = m.cur {
                    self.menu_pick(c);
                }
            }
            Keysym::Left | Keysym::BackSpace
                if m.stack.len() > 1 => {
                    m.back();
                    self.resize_menu();
                }
            // буква: к следующей строке, которая с неё начинается (по кругу); надписи сравниваются переведёнными
            _ => {
                if let Some(ch) = e.utf8.as_deref().and_then(|t| t.chars().next()).filter(|c| c.is_alphanumeric()) {
                    let ch = ch.to_lowercase().next().unwrap_or(ch);
                    let start = m.cur.map(|c| c + 1).unwrap_or(0);
                    let hit = (0..n).map(|k| (start + k) % n).find(|&i| ok(i) && crate::i18n::tr(&rows[i].label).to_lowercase().starts_with(ch));
                    if hit.is_some() {
                        m.cur = hit;
                    }
                }
            }
        }
        self.dirty(&SKind::Menu);
    }

    /// меню окна у курсора (ПКМ по окну в баре или по заголовку)
    pub fn open_window_menu(&mut self, id: u64, out: &str, x: i32, y: i32) {
        let Some(w) = self.st.niri.win(id).cloned() else { return };
        let min = self.st.niri.is_min(&w);
        let mut items = vec![
            MItem::new(if min { "вернуть" } else { "свернуть" }, if min { "up" } else { "min" }, MAct::Win(id, "minimize")),
            MItem::new("развернуть", "max", MAct::Win(id, "maximize")),
            MItem::new("во весь экран", "max", MAct::Win(id, "fullscreen")),
            MItem::new(if w.floating { "в ленту" } else { "плавающим" }, if w.floating { "tile" } else { "float" }, MAct::Win(id, "float")),
            MItem::new("по центру", "grid", MAct::Win(id, "center")),
        ];
        // на другой стол
        let mut wsm = vec![];
        for ws in self.st.niri.ws.iter().filter(|x| x.output == out) {
            let name = ws.name.clone().unwrap_or_else(|| crate::tf!("стол {}", "workspace {}", "área de trabalho {}", ws.idx));
            wsm.push(MItem::new(&name, "right", MAct::Win(id, Box::leak(format!("ws{}", ws.idx).into_boxed_str()))));
        }
        if !wsm.is_empty() {
            items.push(MItem::sub("на стол", "right", wsm));
        }
        items.push(MItem::sep());
        items.push(MItem::new("закрыть", "close", MAct::Win(id, "close")).danger());
        let title = if w.app_id.is_empty() { w.title.clone() } else { w.app_id.clone() };
        self.close_popup();
        self.open_menu(MenuState::new(out, x, y, &title, items));
    }

    pub fn window_op(&mut self, id: u64, op: &str) {
        use serde_json::json;
        let n = &mut self.st.niri;
        match op {
            "minimize" => n.toggle_minimize(id),
            "maximize" => {
                if n.win(id).map(|w| w.floating).unwrap_or(false) {
                    n.act(json!({"MaximizeWindowToEdges": {"id": id}}));
                } else {
                    n.act(json!({"FocusWindow": {"id": id}}));
                    n.act(json!({"MaximizeColumn": {}}));
                }
            }
            "fullscreen" => n.act(json!({"FullscreenWindow": {"id": id}})),
            "float" => n.act(json!({"ToggleWindowFloating": {"id": id}})),
            "center" => {
                n.act(json!({"FocusWindow": {"id": id}}));
                n.act(json!({"CenterWindow": {"id": id}}));
            }
            "close" => n.close_window(id),
            "focus" => {
                if n.win(id).map(|w| n.is_min(w)).unwrap_or(false) {
                    n.restore(id);
                } else {
                    n.act(json!({"FocusWindow": {"id": id}}));
                }
            }
            o if o.starts_with("ws") => {
                if let Ok(idx) = o[2..].parse::<u32>() {
                    n.act(json!({"MoveWindowToWorkspace": {"window_id": id, "reference": {"Index": idx}, "focus": false}}));
                }
            }
            _ => {}
        }
    }

    pub fn open_tray_menu(&mut self, svc: &str, items: Vec<MItem>) {
        if items.is_empty() {
            return;
        }
        let (out, x, y) = self.tray_anchor.clone().unwrap_or_else(|| {
            let out = self.focus_out();
            // бар снизу — меню встанет над ним, у бокового — рядом (open_menu прижимает к нему)
            let y = if crate::bar::low(&self.st.set) { i32::MAX / 2 } else { self.bar_bottom(&out) + 2 };
            (out, if self.st.set.bar_pos == "right" { i32::MAX / 2 } else { 100 }, y)
        });
        let title = self.st.tray.iter().find(|t| t.service == svc).map(|t| t.title.clone()).unwrap_or_default();
        self.open_menu(MenuState::new(&out, x, y, &title, items));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Y5: «назад» возвращает выбор на строку, с которой ушли на подуровень
    #[test]
    fn going_back_keeps_your_place() {
        let mut m = MenuState::new("o", 0, 0, "t", vec![MItem::new("a", "", MAct::WidgetDel(0)), MItem::sub("sub", "", vec![MItem::new("x", "", MAct::WidgetDel(0))])]);
        m.enter(1, "sub".into(), vec![MItem::new("x", "", MAct::WidgetDel(0))]);
        assert_eq!(m.stack.len(), 2);
        m.back();
        assert_eq!((m.stack.len(), m.cur), (1, Some(1)));
        m.back();
        assert_eq!(m.stack.len(), 1, "the top level stays");
    }
}
