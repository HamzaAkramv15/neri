// Подсказка прилипания: пока тащишь заголовок к краю, на экране светится место, куда ляжет окно; отпустил — окно встаёт туда.
// Поверхность живёт только во время такого перетаскивания (в покое её нет и она ничего не стоит), появляется и гаснет через общую
// «Window»-анимацию (Rv::Fade), а между зонами просто переезжает.

use super::snap::{self, Zone};
use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::ui::Ui;
use crate::widgetpanel::{round_fill, round_ring};
use serde_json::json;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use smithay_client_toolkit::shell::WaylandSurface;

/// подсказка на экране: её поверхность, окно, которое тащат, зона и прямоугольник зоны
#[derive(Clone, Debug)]
pub struct SnapHint {
    pub sid: u32,
    pub win: u64,
    pub zone: Zone,
    pub rect: R,
}

/// картинка подсказки: размытая подложка под тонкой акцентной заливкой и рамкой, углы по общему радиусу
pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let tk = crate::orbitkit::tok(ui, st);
    let accent = if crate::orbitkit::on(st) { tk.roles.accent } else { ui.t.red };
    let r = R::new(0, 0, w, h);
    let rad = (if crate::orbitkit::on(st) { tk.radii.lg } else { 8 }).min(w / 2).min(h / 2);
    if st.set.blur_on() {
        ui.cv.blur_round(r, rad);
    }
    round_fill(ui, r, rad, accent.alpha(0.16));
    round_ring(ui, r, rad, 2, accent.alpha(0.78));
}

const ALL: [Zone; 9] = [Zone::Left, Zone::Right, Zone::Top, Zone::Bottom, Zone::Max, Zone::TopLeft, Zone::TopRight, Zone::BottomLeft, Zone::BottomRight];

impl App {
    /// рабочая область монитора: весь экран без места бара
    pub fn work_area(&self, out: &str) -> R {
        let (ow, oh) = self.output_size(out);
        // панель задач держит свой край: окна ложатся рядом с ней
        let tb = self.find_on(&SKind::Taskbar, out).map(|_| super::taskbar::Edge::parse(&self.st.set.desk_taskbar_edge));
        super::taskbar::area((ow, oh), self.bar_reserve(out), tb)
    }

    /// отступ между зонами и от краёв: тот же, что между окнами ленты
    pub(super) fn snap_gap(&self) -> i32 {
        self.st.set.win_gap.clamp(0, 24)
    }

    /// указатель (абсолютный, на мониторе `out`) тащит заголовок окна `win`: показать, убрать или переставить подсказку
    pub fn snap_update(&mut self, win: u64, out: &str, ax: f64, ay: f64) {
        if !(self.st.niri.desk_any() && self.st.set.titlebars && self.st.set.desk_snap) {
            return;
        }
        let area = self.work_area(out);
        let zone = snap::zone_at(area, ax, ay);
        match (zone, self.snap.clone()) {
            (None, Some(h)) => {
                self.snap = None;
                self.close(h.sid);
            }
            (Some(z), Some(h)) if h.zone == z && h.win == win => {}
            (Some(z), cur) => {
                let rect = snap::zone_rect(area, z, self.snap_gap());
                match cur {
                    Some(h) if self.surfs.contains_key(&h.sid) && !self.surfs[&h.sid].closing => {
                        if let Some(s) = self.surfs.get_mut(&h.sid) {
                            if (s.w, s.h) != (rect.w, rect.h) {
                                s.layer.set_size(rect.w as u32, rect.h as u32);
                                s.layer.commit();
                            }
                            s.dirty = true;
                        }
                        self.move_surface(h.sid, rect.x, rect.y);
                        self.snap = Some(SnapHint { sid: h.sid, win, zone: z, rect });
                    }
                    other => {
                        if let Some(h) = other {
                            self.close(h.sid);
                        }
                        let sid = self.mk(SKind::Snap, out, Layer::Overlay, "neri-snap", Anchor::TOP | Anchor::LEFT, (rect.w, rect.h), (rect.y, 0, 0, rect.x), -1, KeyboardInteractivity::None);
                        if let Some(s) = self.surfs.get_mut(&sid) {
                            // насквозь для мыши: подсказка ничего не ловит
                            s.input = Some(vec![]);
                        }
                        self.snap = Some(SnapHint { sid, win, zone: z, rect });
                    }
                }
            }
            (None, None) => {}
        }
    }

    /// заголовок отпустили: если подсказка горела — окно встаёт в зону. true — окно поставлено (дальше его не двигать)
    pub fn snap_commit(&mut self, win: u64) -> bool {
        let Some(h) = self.snap.take() else { return false };
        self.close(h.sid);
        if h.win != win {
            return false;
        }
        if let Some(w) = self.st.niri.win(win) {
            let (sw, sh) = (w.layout.size.0.round() as i32, w.layout.size.1.round() as i32);
            self.pre_snap.entry(win).or_insert((sw, sh));
        }
        self.snap_to(win, h.rect);
        true
    }

    /// поставить окно так, чтобы вместе с заголовком оно заняло `zone`
    pub fn snap_to(&mut self, win: u64, zone: R) {
        let c = snap::client_rect(zone, super::chrome::title_h(&self.st.set));
        // где окно сейчас: niri уже получил все сдвиги заголовка, а его ответ ещё мог не дойти
        let base = self.drag_base.take().filter(|b| b.0 == win).map(|b| b.1);
        let sent = self.tdrag.filter(|t| t.0 == win).map(|t| t.1).unwrap_or((0.0, 0.0));
        let Some((cx, cy)) = base.map(|b| (b.0 + sent.0, b.1 + sent.1)).or_else(|| self.st.niri.win(win).and_then(|w| w.layout.pos)) else { return };
        self.tdrag = None;
        self.st.niri.act(json!({"SetWindowWidth": {"id": win, "change": {"SetFixed": c.w}}}));
        self.st.niri.act(json!({"SetWindowHeight": {"id": win, "change": {"SetFixed": c.h}}}));
        self.st.niri.act(json!({"MoveFloatingWindow": {"id": win, "x": {"AdjustFixed": c.x as f64 - cx}, "y": {"AdjustFixed": c.y as f64 - cy}}}));
    }

    /// Super+стрелка: сдвинуть окно в фокусе на следующую зону (из свободного места — половина или весь экран, вниз из зоны — назад)
    pub fn snap_key(&mut self, dir: &str) {
        let Some(w) = self.st.niri.focused_win().cloned() else { return };
        // Super+стрелки привязаны для всех столов сразу: на столе-ленте стрелка двигает фокус, как раньше
        if !(self.st.niri.desk_on_win(&w) && self.st.set.desk_snap) {
            let a = match dir {
                "left" => "FocusColumnLeft",
                "right" => "FocusColumnRight",
                "up" => "FocusWindowOrWorkspaceUp",
                _ => "FocusWindowOrWorkspaceDown",
            };
            self.st.niri.act(json!({ a: {} }));
            return;
        }
        let Some((x, y)) = w.layout.pos.filter(|_| w.floating) else { return };
        let out = self.st.niri.ws.iter().find(|s| Some(s.id) == w.ws).map(|s| s.output.clone()).unwrap_or_else(|| self.focus_out());
        let area = self.work_area(&out);
        let gap = self.snap_gap();
        let now = R::new(x.round() as i32, y.round() as i32, w.layout.size.0.round() as i32, w.layout.size.1.round() as i32);
        let cur = ALL.iter().copied().find(|z| {
            let c = snap::client_rect(snap::zone_rect(area, *z, gap), super::chrome::title_h(&self.st.set));
            (c.x - now.x).abs() <= 3 && (c.y - now.y).abs() <= 3 && (c.w - now.w).abs() <= 3 && (c.h - now.h).abs() <= 3
        });
        let d = match dir {
            "left" => 'l',
            "right" => 'r',
            "up" => 'u',
            _ => 'd',
        };
        match snap::step(cur, d) {
            Some(z) => {
                self.pre_snap.entry(w.id).or_insert((now.w, now.h));
                self.tdrag = None;
                self.drag_base = Some((w.id, (x, y)));
                self.snap_to(w.id, snap::zone_rect(area, z, gap));
            }
            None => {
                // из зоны вниз или в сторону, откуда пришли: прежний размер, место на столе то же
                if let Some((pw, ph)) = self.pre_snap.remove(&w.id) {
                    self.st.niri.act(json!({"SetWindowWidth": {"id": w.id, "change": {"SetFixed": pw}}}));
                    self.st.niri.act(json!({"SetWindowHeight": {"id": w.id, "change": {"SetFixed": ph}}}));
                }
            }
        }
        self.sync_titles();
    }

    /// заголовок тянут впервые: запомнить, где стояло окно, пока ответы niri не запутали счёт
    /// Окно, которое прилипло, при первом сдвиге за заголовок получает прежний размер (как в GNOME и Windows); указатель остаётся на том же
    /// месте заголовка (доле его ширины). Возвращает, на сколько пикселей окно уехало вправо (заголовок под рукой надо сдвинуть так же).
    pub fn snap_drag_begin(&mut self, win: u64, sid: u32, ax: f64) -> i32 {
        if self.drag_base.map(|b| b.0) == Some(win) {
            return 0;
        }
        let Some(w) = self.st.niri.win(win) else { return 0 };
        let Some((x0, y0)) = w.layout.pos else { return 0 };
        let size = w.layout.size;
        self.drag_base = Some((win, (x0, y0)));
        let Some((pw, ph)) = self.pre_snap.remove(&win) else { return 0 };
        if (size.0 - pw as f64).abs() < 4.0 && (size.1 - ph as f64).abs() < 4.0 {
            return 0;
        }
        let ratio = ((ax - x0) / size.0.max(1.0)).clamp(0.05, 0.95);
        let shift = (ax - ratio * pw as f64 - x0).round();
        self.st.niri.act(json!({"SetWindowWidth": {"id": win, "change": {"SetFixed": pw}}}));
        self.st.niri.act(json!({"SetWindowHeight": {"id": win, "change": {"SetFixed": ph}}}));
        self.st.niri.act(json!({"MoveFloatingWindow": {"id": win, "x": {"AdjustFixed": shift}, "y": {"AdjustFixed": 0.0}}}));
        self.drag_base = Some((win, (x0 + shift, y0)));
        // полоса заголовка в руке: новая ширина (ответ niri придёт позже, а сдвиг ведёт сама рука)
        if let Some(s) = self.surfs.get_mut(&sid) {
            s.layer.set_size(pw as u32, s.h as u32);
            s.layer.commit();
        }
        shift as i32
    }

    /// заголовок или ручка отпущены: окно встаёт в зону под подсказкой, иначе остаётся где отпустили (не под баром)
    pub fn title_release(&mut self, win: u64, title: bool) {
        if title && self.snap_commit(win) {
            self.sync_titles();
        } else {
            self.title_drag_end(win);
        }
        self.snap_cancel();
    }

    /// перетаскивание кончилось не прилипанием: подсказка гаснет, запомненное место забывается
    pub fn snap_cancel(&mut self) {
        self.drag_base = None;
        if let Some(h) = self.snap.take() {
            self.close(h.sid);
        }
    }
}
