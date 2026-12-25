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
    v.sort_by_key(|w| w.id);
    v
}

/// клетки записей слева направо внутри плашки шириной `w`: n штук, ширина одинаковая, не уже MIN_W и не шире MAX_W
pub fn cells(w: i32, n: i32) -> Vec<R> {
    if n <= 0 {
        return vec![];
    }
    let x0 = PAD + LAUNCH_W + 2 * GAP;
    let avail = (w - x0 - PAD).max(0);
    let each = ((avail - (n - 1) * GAP) / n).clamp(MIN_W, MAX_W);
    let y = (PLATE_H - CELL_H) / 2;
    (0..n).map(|i| R::new(x0 + i * (each + GAP), y, each, CELL_H)).filter(|c| c.right() <= w - PAD).collect()
}

pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, _h: i32) {
    let orbit = orbitkit::on(st);
    let tk = orbitkit::tok(ui, st);
    let roles = tk.roles;
    let plate = R::new(MARGIN, 0, (w - 2 * MARGIN).max(0), PLATE_H);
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
    let l = R::new(inner.x + PAD, inner.y + (PLATE_H - CELL_H) / 2, LAUNCH_W, CELL_H);
    let hot = ui.hover(l);
    if hot {
        round_fill(ui, l, tk.radii.sm, tk.surface_hover.alpha(0.9));
    }
    orbitkit::glyph(ui, "grid", l, 18, if hot { roles.text } else { roles.text_sub });
    ui.note(neri_px::a11y::Role::Button, "запуск программ", "", l, false, false, true, 0.0);
    ui.zone(l, Act::Launcher, Cur::Pointer);
    // записи
    let wins = entries(st, out);
    let cs = cells(plate.w, wins.len() as i32);
    for (win, c) in wins.iter().zip(cs) {
        let c = R::new(c.x + plate.x, c.y + plate.y, c.w, c.h);
        let min = st.niri.is_min(win);
        let active = win.focused && !min;
        let hot = ui.hover(c);
        if active {
            round_fill(ui, c, tk.radii.sm, accent.alpha(0.14));
            round_ring(ui, c, tk.radii.sm, 1, accent.alpha(0.32));
        } else if hot {
            round_fill(ui, c, tk.radii.sm, tk.surface_hover.alpha(0.9));
        }
        let icon = icons::icon_for(&st.apps, &win.app_id);
        let wide = c.w >= ICON_ONLY;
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
        let m = R::new(c.x + (c.w - mw) / 2, c.bottom() - 4, mw, 3);
        round_fill(ui, m, 1, col);
        if win.urgent {
            round_fill(ui, R::new(c.right() - 12, c.y + 6, 6, 6), 3, roles.warning);
        }
        let label = if win.title.is_empty() { &win.app_id } else { &win.title };
        ui.note(neri_px::a11y::Role::Button, label, "", c, false, active, true, 0.0);
        ui.zone(c, Act::TbWin(win.id), Cur::Pointer);
    }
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
            return;
        }
        for out in outs {
            if self.find_on(&SKind::Taskbar, &out).is_none() && self.out_is_desk(&out) {
                self.mk(SKind::Taskbar, &out, Layer::Top, "neri-taskbar", Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT, (0, TB_H), (0, 0, 0, 0), TB_H, KeyboardInteractivity::None);
            }
        }
    }

    /// на видимом столе монитора включён «стол» (панель задач нужна только там)
    fn out_is_desk(&self, out: &str) -> bool {
        self.st.niri.active_ws(out).is_some_and(|w| self.st.niri.desk_on_ws(Some(w.id)))
    }

    /// щелчок по записи: левая — в фокус / свернуть / вернуть, средняя — закрыть, правая — меню окна
    pub fn taskbar_click(&mut self, id: u64, button: u32, out: &str, x: i32, y: i32) {
        const RMB: u32 = 0x111;
        const MMB: u32 = 0x112;
        match button {
            RMB => self.open_window_menu(id, out, x, y - 8),
            MMB => self.st.niri.close_window(id),
            _ => self.st.niri.toggle_minimize(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_few_windows_get_wide_cells_and_many_get_icons() {
        assert!(cells(1904, 3)[0].w >= ICON_ONLY);
        assert!(cells(1904, 30)[0].w < ICON_ONLY);
    }
}
