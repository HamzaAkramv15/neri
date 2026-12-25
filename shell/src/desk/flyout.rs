// Выбор раскладки при наведении на «развернуть» (как в Windows 11): курсор постоял на средней кнопке заголовка — под ней встаёт
// плашка с раскладками (половины, трети, две трети и одна, четверти); щелчок по клетке ставит окно в эту зону. Плашка — отдельная
// поверхность слоя Overlay, она есть только пока над ней курсор; ожидание и слежение — одноразовые таймеры, в покое ничего не тикает.

use super::{chrome, snap, snap::Zone};
use crate::app::{App, SKind, State};
use crate::gfx::R;
use crate::orbitkit;
use crate::ui::{Act, Cur, Ui};
use crate::widgetpanel::{round_fill, round_ring};
use calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use std::time::{Duration, Instant};

/// сколько курсор стоит на кнопке, прежде чем встанет плашка, и сколько можно быть вне неё, прежде чем она уйдёт
const DWELL: Duration = Duration::from_millis(420);
const GRACE: Duration = Duration::from_millis(280);
/// клетка раскладки (миниатюра экрана), отступы плашки и зазор между раскладками
const TILE_W: i32 = 76;
const TILE_H: i32 = 48;
const PAD: i32 = 12;
const GAP: i32 = 10;
/// зазор между зонами в миниатюре и угол миниатюры
const MINI_GAP: i32 = 3;
/// расстояние от кнопки до плашки
const BELOW: i32 = 6;

pub struct Fly {
    pub sid: u32,
    pub win: u64,
    pub portrait: bool,
    /// с какого момента курсор вне кнопки и плашки
    pub off: Option<Instant>,
}

/// центр зоны `zi` раскладки `li` (для картинки с наведённым курсором)
pub fn zone_centre(li: usize, zi: usize, portrait: bool) -> (f64, f64) {
    let tile = R::new(PAD + li as i32 * (TILE_W + GAP), PAD, TILE_W, TILE_H);
    let m = mini(tile, snap::layouts(portrait)[li][zi]);
    ((m.x + m.w / 2) as f64, (m.y + m.h / 2) as f64)
}

/// размер плашки на `n` раскладок
pub fn size(n: usize) -> (i32, i32) {
    let n = n as i32;
    (2 * PAD + n * TILE_W + (n - 1) * GAP, 2 * PAD + TILE_H)
}

/// миниатюра зоны внутри клетки раскладки
pub fn mini(tile: R, z: Zone) -> R {
    let r = snap::zone_rect(R::new(0, 0, tile.w, tile.h), z, MINI_GAP);
    R::new(tile.x + r.x, tile.y + r.y, r.w, r.h)
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let Some(fl) = st.flyout else { return };
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let rad = tk.radii.lg.min(h / 2);
    let own = orbitkit::Own { radius: rad, alpha: 0.0, border: -1, shadow: -1, blur: st.set.blur_on(), room: 0 };
    orbitkit::plate(ui, st, R::new(0, 0, w, h), neri_px::tokens::Plate::Popup, &own);
    for (li, lay) in snap::layouts(fl.1).iter().enumerate() {
        let tile = R::new(PAD + li as i32 * (TILE_W + GAP), PAD, TILE_W, TILE_H);
        round_fill(ui, tile, tk.radii.sm, roles.background.alpha(0.55));
        round_ring(ui, tile, tk.radii.sm, 1, roles.border);
        for (zi, z) in lay.iter().enumerate() {
            let m = mini(tile, *z);
            let hot = ui.hover(m);
            let fill = if hot { roles.accent.alpha(0.85) } else { roles.text_sub.alpha(0.28) };
            round_fill(ui, m, (tk.radii.sm - 2).max(2), fill);
            ui.note(neri_px::a11y::Role::Button, "раскладка окон", "", m, false, false, true, 0.0);
            ui.zone(m, Act::FlyPick(fl.0, li as u8, zi as u8), Cur::Pointer);
        }
    }
}

impl App {
    /// курсор встал на «развернуть» окна `win`: через DWELL, если он всё ещё там, встанет плашка
    pub fn flyout_hover(&mut self, win: u64) {
        if !(self.st.niri.desk_any() && self.st.set.desk_snap && self.st.set.titlebars) || self.fly.as_ref().is_some_and(|f| f.win == win) {
            return;
        }
        let _ = self.handle.insert_source(Timer::from_duration(DWELL), move |_, _, app: &mut App| {
            app.flyout_open(win);
            TimeoutAction::Drop
        });
    }

    fn over_max(&self) -> Option<u64> {
        let (sid, x, y) = self.ptr?;
        match self.zone_at(sid, x, y)?.act {
            Act::TMax(id) => Some(id),
            _ => None,
        }
    }

    fn flyout_open(&mut self, win: u64) {
        if self.fly.is_some() || self.over_max() != Some(win) || self.press.is_some() {
            return;
        }
        let Some(w) = self.st.niri.win(win).cloned() else { return };
        let Some((wx, wy)) = w.layout.pos.filter(|_| w.floating) else { return };
        let out = self.st.niri.ws.iter().find(|s| Some(s.id) == w.ws).map(|s| s.output.clone()).unwrap_or_else(|| self.focus_out());
        let area = self.work_area(&out);
        let portrait = area.h > area.w * 6 / 5;
        let th = chrome::title_h(&self.st.set);
        let (bx, _, _) = chrome::layout(w.layout.size.0.round() as i32, self.st.set.title_left, th);
        let i = chrome::button_order(self.st.set.title_left).iter().position(|k| *k == "max").unwrap_or(1);
        let (fw, fh) = size(snap::layouts(portrait).len());
        // под серединой кнопки, не выходя за рабочую область
        let cx = wx.round() as i32 + bx[i] + chrome::BTN_W / 2;
        let x = (cx - fw / 2).clamp(area.x, (area.right() - fw).max(area.x));
        let y = (wy.round() as i32 + BELOW).min((area.bottom() - fh).max(area.y));
        let sid = self.mk(SKind::Flyout, &out, Layer::Overlay, "neri-snap-flyout", Anchor::TOP | Anchor::LEFT, (fw, fh), (y, 0, 0, x), -1, KeyboardInteractivity::None);
        self.st.flyout = Some((win, portrait));
        self.fly = Some(Fly { sid, win, portrait, off: None });
        let _ = self.handle.insert_source(Timer::from_duration(GRACE / 2), |_, _, app: &mut App| app.flyout_watch());
    }

    /// пока плашка стоит: курсор на кнопке или на плашке — держим; вне обоих дольше GRACE — убираем
    fn flyout_watch(&mut self) -> TimeoutAction {
        let Some(f) = self.fly.as_ref() else { return TimeoutAction::Drop };
        let (sid, win) = (f.sid, f.win);
        let on = self.over_max() == Some(win) || self.ptr.map(|p| p.0) == Some(sid);
        if on {
            if let Some(f) = self.fly.as_mut() {
                f.off = None;
            }
        } else {
            let since = self.fly.as_mut().map(|f| *f.off.get_or_insert_with(Instant::now)).unwrap_or_else(Instant::now);
            if since.elapsed() >= GRACE {
                self.flyout_close();
                return TimeoutAction::Drop;
            }
        }
        TimeoutAction::ToDuration(GRACE / 2)
    }

    pub fn flyout_close(&mut self) {
        if let Some(f) = self.fly.take() {
            self.close(f.sid);
        }
        self.st.flyout = None;
    }

    /// щелчок по зоне раскладки: окно встаёт в неё
    pub fn flyout_pick(&mut self, win: u64, li: u8, zi: u8) {
        let portrait = self.fly.as_ref().map(|f| f.portrait).unwrap_or(false);
        self.flyout_close();
        let Some(zone) = snap::layouts(portrait).get(li as usize).and_then(|l| l.get(zi as usize)).copied() else { return };
        let Some(w) = self.st.niri.win(win).cloned() else { return };
        let out = self.st.niri.ws.iter().find(|s| Some(s.id) == w.ws).map(|s| s.output.clone()).unwrap_or_else(|| self.focus_out());
        let rect = snap::zone_rect(self.work_area(&out), zone, self.snap_gap());
        self.pre_snap.entry(win).or_insert((w.layout.size.0.round() as i32, w.layout.size.1.round() as i32));
        self.st.niri.act(serde_json::json!({"FocusWindow": {"id": win}}));
        self.snap_to(win, rect);
        self.sync_titles();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flyout_fits_its_tiles_and_a_mini_zone_stays_inside_its_tile() {
        for n in [2, 4] {
            let (w, h) = size(n);
            let last = PAD + (n as i32 - 1) * (TILE_W + GAP) + TILE_W;
            assert_eq!(w, last + PAD);
            assert_eq!(h, 2 * PAD + TILE_H);
        }
        let tile = R::new(PAD, PAD, TILE_W, TILE_H);
        for lay in snap::layouts(false).into_iter().chain(snap::layouts(true)) {
            for z in lay {
                let m = mini(tile, z);
                assert!(m.x >= tile.x && m.right() <= tile.right() && m.y >= tile.y && m.bottom() <= tile.bottom() && m.w >= 8 && m.h >= 8, "{z:?}");
            }
        }
    }
}
