// Список окон над записью панели задач: курсор постоял на записи — рядом встаёт плашка с названиями окон записи (у группы — всех;
// у записи только со значком — полное название). Миниатюр нет: безопасного источника картинки окна нет (см. CHANGELOG). Строка —
// окно: щелчок выводит его вперёд (свёрнутое возвращается), крестик закрывает. Плашка — отдельная поверхность Overlay, она есть,
// пока над ней или над записью курсор; ожидание и слежение — одноразовые таймеры, в покое ничего не тикает.

use super::taskbar::{self, Edge};
use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::icons;
use crate::niri::Win;
use crate::orbitkit::{self, centre};
use crate::ui::{Act, Cur, Ui};
use crate::widgetpanel::{round_fill, round_ring};
use calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use std::time::{Duration, Instant};

const DWELL: Duration = Duration::from_millis(420);
const GRACE: Duration = Duration::from_millis(300);
pub const W: i32 = 280;
const ROW_H: i32 = 32;
const PAD: i32 = 8;
const MAX_ROWS: usize = 10;
const GAP: i32 = 6;

pub struct Tbh {
    pub sid: u32,
    /// запись панели, у которой стоим (любое её окно)
    pub entry: u64,
    pub off: Option<Instant>,
}

pub fn size(rows: usize) -> (i32, i32) {
    let n = rows.clamp(1, MAX_ROWS) as i32;
    (W, 2 * PAD + n * ROW_H)
}

/// строка `i` в плашке
pub fn row_rect(i: usize) -> R {
    R::new(PAD, PAD + i as i32 * ROW_H, W - 2 * PAD, ROW_H - 3)
}

/// где встанет плашка размера `(w, h)` рядом с записью `c` (в координатах монитора `screen`) у края `edge`: по центру записи, не выходя за экран
pub fn place(edge: Edge, c: R, (w, h): (i32, i32), screen: (i32, i32)) -> (i32, i32) {
    let (x, y) = match edge {
        Edge::Bottom => (c.x + c.w / 2 - w / 2, c.y - h - GAP),
        Edge::Top => (c.x + c.w / 2 - w / 2, c.bottom() + GAP),
        Edge::Left => (c.right() + GAP, c.y + c.h / 2 - h / 2),
        Edge::Right => (c.x - w - GAP, c.y + c.h / 2 - h / 2),
    };
    (x.clamp(0, (screen.0 - w).max(0)), y.clamp(0, (screen.1 - h).max(0)))
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some(ids) = st.tbhover.as_ref() else { return };
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let own = orbitkit::Own { radius: tk.radii.lg, alpha: 0.0, border: -1, shadow: -1, blur: st.set.blur_on(), room: 0 };
    orbitkit::plate(ui, st, R::new(0, 0, w, h), neri_px::tokens::Plate::Popup, &own);
    for (i, id) in ids.iter().take(MAX_ROWS).enumerate() {
        let Some(win) = st.niri.win(*id) else { continue };
        let r = row_rect(i);
        let min = st.niri.is_min(win);
        let hot = ui.hover(r);
        if win.focused && !min {
            round_fill(ui, r, tk.radii.sm, roles.accent.alpha(0.14));
            round_ring(ui, r, tk.radii.sm, 1, roles.accent.alpha(0.3));
        } else if hot {
            round_fill(ui, r, tk.radii.sm, tk.surface_hover.alpha(0.9));
        }
        let icon = icons::icon_for(&st.apps, &win.app_id);
        let ip = centre(R::new(r.x + 8, r.y, 18, r.h), 18, 18);
        ui.app_icon(&icon, ip.x, ip.y, 18, if min { 0.45 } else { 1.0 });
        let name = if win.title.is_empty() { win.app_id.clone() } else { win.title.clone() };
        let close = R::new(r.right() - 26, r.y + (r.h - 22) / 2, 22, 22);
        let tx = r.x + 8 + 18 + 8;
        let ink = if min { roles.text_sub.alpha(0.7) } else if win.focused { roles.text } else { roles.text_sub };
        ui.text_in(orbitkit::small(), R::new(tx, r.y, close.x - tx - 4, r.h), &name, ink);
        ui.note(neri_px::a11y::Role::Button, &name, "", r, false, win.focused, true, 0.0);
        ui.zone(r, Act::TbPick(*id), Cur::Pointer);
        if hot {
            let ch = ui.hover(close);
            if ch {
                round_fill(ui, close, 11, roles.error.alpha(0.25));
            }
            orbitkit::glyph(ui, "close", close, 12, if ch { roles.error } else { roles.text_sub });
            ui.note(neri_px::a11y::Role::Button, "закрыть окно", "", close, false, false, true, 0.0);
            ui.zone(close, Act::TbCloseWin(*id), Cur::Pointer);
        }
    }
}

impl App {
    /// курсор встал на запись панели с окном `id`: через DWELL, если он всё ещё на этой записи, встанет плашка
    pub fn tbhover_hover(&mut self, id: u64) {
        if !self.st.set.desk_taskbar_list || self.tbh.as_ref().is_some_and(|t| t.entry == id) || self.press.is_some() {
            return;
        }
        let _ = self.handle.insert_source(Timer::from_duration(DWELL), move |_, _, app: &mut App| {
            if app.tb_under().is_some_and(|(_, u, _)| u == id) {
                let _ = app.tbhover_open(id);
            }
            TimeoutAction::Drop
        });
    }

    /// окно записи под курсором (в панели задач)
    fn tb_under(&self) -> Option<(u32, u64, R)> {
        let (sid, x, y) = self.ptr?;
        let z = self.zone_at(sid, x, y)?;
        match z.act {
            Act::TbWin(id) => Some((sid, id, z.r)),
            _ => None,
        }
    }

    pub fn tbhover_open(&mut self, id: u64) -> Result<(), &'static str> {
        if self.tbh.is_some() || self.fly.is_some() || self.st.modal.is_some() {
            return Err("busy");
        }
        // запись окна `id` в поверхности панели
        let Some((tsid, rect)) = self.surfs.iter().filter(|(_, s)| s.kind == SKind::Taskbar).find_map(|(sid, s)| s.zones.iter().find(|z| z.act == Act::TbWin(id)).map(|z| (*sid, z.r))) else { return Err("no entry zone") };
        let Some(out) = self.surfs.get(&tsid).map(|s| s.output.clone()) else { return Err("no output") };
        let edge = Edge::parse(&self.st.set.desk_taskbar_edge);
        let (ow, oh) = self.output_size(&out);
        let len = if edge.side() { oh } else { ow } - 2 * taskbar::MARGIN;
        let Some(grp) = taskbar::groups(&self.st, &out, len).into_iter().find(|g| g.iter().any(|w| w.id == id)) else { return Err("no group") };
        let ids: Vec<u64> = grp.iter().map(|w| w.id).collect();
        // запись в координатах монитора: поверхность панели растянута вдоль края и стоит у него
        let c = match edge {
            Edge::Bottom => R::new(rect.x, oh - taskbar::TB_H + rect.y, rect.w, rect.h),
            Edge::Right => R::new(ow - taskbar::TB_H + rect.x, rect.y, rect.w, rect.h),
            Edge::Top | Edge::Left => rect,
        };
        let (pw, ph) = size(ids.len());
        let (x, y) = place(edge, c, (pw, ph), (ow, oh));
        let sid = self.mk(SKind::TbHover, &out, Layer::Overlay, "neri-taskbar-list", Anchor::TOP | Anchor::LEFT, (pw, ph), (y, 0, 0, x), -1, KeyboardInteractivity::None);
        self.st.tbhover = Some(ids);
        self.tbh = Some(Tbh { sid, entry: id, off: None });
        let _ = self.handle.insert_source(Timer::from_duration(GRACE / 2), |_, _, app: &mut App| app.tbhover_watch());
        Ok(())
    }

    /// пока плашка стоит: курсор на записи или на плашке — держим; вне обоих дольше GRACE — убираем
    fn tbhover_watch(&mut self) -> TimeoutAction {
        let Some(t) = self.tbh.as_ref() else { return TimeoutAction::Drop };
        let (sid, entry) = (t.sid, t.entry);
        let same = self.st.tbhover.as_ref().is_some_and(|ids| self.tb_under().is_some_and(|(_, id, _)| ids.contains(&id)));
        let on = same || self.ptr.map(|p| p.0) == Some(sid) || super::switcher::test_hold();
        let _ = entry;
        if on {
            if let Some(t) = self.tbh.as_mut() {
                t.off = None;
            }
        } else {
            let since = self.tbh.as_mut().map(|t| *t.off.get_or_insert_with(Instant::now)).unwrap_or_else(Instant::now);
            if since.elapsed() >= GRACE {
                self.tbhover_close();
                return TimeoutAction::Drop;
            }
        }
        TimeoutAction::ToDuration(GRACE / 2)
    }

    pub fn tbhover_close(&mut self) {
        if let Some(t) = self.tbh.take() {
            self.close(t.sid);
        }
        self.st.tbhover = None;
    }

    /// строка плашки: окно вперёд (свёрнутое возвращается)
    pub fn tbhover_pick(&mut self, id: u64) {
        self.tbhover_close();
        self.st.niri.toggle_minimize_or_focus(id);
    }

    pub fn tbhover_close_win(&mut self, id: u64) {
        self.st.niri.close_window(id);
        if let Some(ids) = self.st.tbhover.as_mut() {
            ids.retain(|x| *x != id);
            if ids.is_empty() {
                self.tbhover_close();
            }
        }
        self.dirty(&SKind::TbHover);
    }
}

/// окна записи для картинки: три окна одной программы, одно свёрнуто
pub fn demo(st: &mut State) -> Vec<Win> {
    let titles = ["~/projects/neri", "cargo test --release", "journalctl -f"];
    let wins: Vec<Win> = titles.iter().enumerate().map(|(i, t)| Win { id: i as u64 + 1, app_id: "kitty".into(), title: (*t).into(), ws: Some(1), focused: i == 0, floating: true, ..Default::default() }).collect();
    st.niri.wins = wins.clone();
    st.niri.hidden.push(3);
    st.tbhover = Some(wins.iter().map(|w| w.id).collect());
    wins
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_stands_by_its_entry_and_stays_on_the_screen() {
        let screen = (1920, 1080);
        let (w, h) = size(3);
        for (edge, c) in [(Edge::Bottom, R::new(100, 1032, 120, 36)), (Edge::Top, R::new(1800, 14, 120, 36)), (Edge::Left, R::new(14, 40, 36, 36)), (Edge::Right, R::new(1870, 1060, 36, 36))] {
            let (x, y) = place(edge, c, (w, h), screen);
            assert!(x >= 0 && y >= 0 && x + w <= screen.0 && y + h <= screen.1, "{edge:?} inside the screen");
            let r = R::new(x, y, w, h);
            assert!(r.right() <= c.x || r.x >= c.right() || r.bottom() <= c.y || r.y >= c.bottom(), "{edge:?}: it does not cover its own entry");
        }
        assert_eq!(size(40).1, 2 * PAD + MAX_ROWS as i32 * ROW_H, "the list stops at ten rows");
        for i in 0..MAX_ROWS {
            let r = row_rect(i);
            assert!(r.x >= PAD && r.right() <= W - PAD && r.bottom() <= size(MAX_ROWS).1 - PAD);
        }
    }
}
